// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

//! Calls as information (decision 018). Flim never answers a call message and
//! never says it can take calls. It shows that a call rang or happened, and
//! what Signal syncs about calls the user's other devices handled.

use libsignal_protocol::ServiceId;
use libsignal_service::proto::{
    CallMessage,
    call_message::{hangup, offer},
    sync_message::{CallEvent, call_event},
};
use rusqlite::{OptionalExtension, params};

use crate::{
    Result,
    db::Db,
    groups,
    messages::{self, ChatId, MessageKind},
};

/// A call that rings for longer than this is a missed call, and one older
/// than this when it arrives never rings.
pub const RINGS_FOR_MS: u64 = 60_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum CallKind {
    Voice,
    Video,
    Group,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum CallOutcome {
    /// Answered, here or on another device.
    Answered,
    /// Incoming, and nobody answered.
    Missed,
    /// Outgoing, and nobody answered.
    NoAnswer,
    /// A group call that someone started.
    Started,
}

/// A call as a line in a chat. The length of a call is not here: Signal does
/// not sync it.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct CallLine {
    pub kind: CallKind,
    pub outgoing: bool,
    pub outcome: CallOutcome,
    /// For a group call that was started: who started it.
    pub who: Option<String>,
}

impl CallLine {
    pub(crate) fn code(&self) -> String {
        format!(
            "{}:{}:{}:{}",
            self.kind as u8,
            u8::from(self.outgoing),
            self.outcome as u8,
            self.who.as_deref().unwrap_or("")
        )
    }

    pub(crate) fn parse(text: &str) -> Option<Self> {
        let mut parts = text.splitn(4, ':');
        let kind = match parts.next()? {
            "0" => CallKind::Voice,
            "1" => CallKind::Video,
            "2" => CallKind::Group,
            _ => return None,
        };
        let outgoing = parts.next()? == "1";
        let outcome = match parts.next()? {
            "0" => CallOutcome::Answered,
            "1" => CallOutcome::Missed,
            "2" => CallOutcome::NoAnswer,
            "3" => CallOutcome::Started,
            _ => return None,
        };
        let who = parts
            .next()
            .filter(|who| !who.is_empty())
            .map(str::to_owned);
        Some(Self {
            kind,
            outgoing,
            outcome,
            who,
        })
    }
}

/// A call that is ringing now.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct Ringing {
    pub chat_id: String,
    pub kind: CallKind,
    /// When it started, in milliseconds.
    pub since: u64,
}

fn call_line_body(call_id: u64, line: &CallLine) -> String {
    format!("call:{call_id}:{}", line.code())
}

/// Puts the line for a call in its chat, if the call has none yet. A missed
/// call is unread.
fn put_line(db: &Db, chat: &ChatId, call_id: u64, at: u64, line: &CallLine) -> Result<()> {
    let body = call_line_body(call_id, line);
    let unread = line.outcome == CallOutcome::Missed;
    let existing: Option<i64> = db.run(|c| {
        c.query_row(
            "SELECT id FROM messages WHERE chat_id = ?1 AND kind = 2 AND body LIKE ?2",
            params![chat.to_text(), format!("call:{call_id}:%")],
            |row| row.get(0),
        )
        .optional()
    })?;
    if existing.is_some() {
        return Ok(());
    }
    let id = crate::conversation::call_line(db, chat, at, &body, unread)?;
    if unread {
        crate::notify::missed_call(db, chat, call_id, id, at)?;
    }
    Ok(())
}

/// Corrects the line of a call, if it has one, with what another device of the
/// user's says: that is who handled it. One that was not missed after all is
/// read, and one that was read stays read.
fn correct_line(db: &Db, chat: &ChatId, call_id: u64, line: &CallLine) -> Result<()> {
    db.run(|c| {
        c.execute(
            "UPDATE messages SET body = ?1, read = read OR ?2
             WHERE chat_id = ?3 AND kind = 2 AND body LIKE ?4",
            params![
                call_line_body(call_id, line),
                line.outcome != CallOutcome::Missed,
                chat.to_text(),
                format!("call:{call_id}:%")
            ],
        )
    })?;
    Ok(())
}

fn chat_of(db: &Db, id: &[u8]) -> Result<Option<ChatId>> {
    Ok(match id.len() {
        16 => uuid::Uuid::from_slice(id)
            .ok()
            .map(|uuid| ChatId::Contact(ServiceId::from(libsignal_core::Aci::from(uuid)))),
        17 => ServiceId::parse_from_service_id_binary(id).map(ChatId::Contact),
        32 => groups::chat_of_group_id(db, id)?,
        _ => None,
    })
}

/// What another device of the user's says about a call: it was answered, not
/// answered, or removed from the call history.
pub(crate) fn apply_event(db: &Db, event: &CallEvent) -> Result<()> {
    let (Some(conversation), Some(call_id), Some(at)) = (
        event.conversation_id.as_deref(),
        event.call_id,
        event.timestamp,
    ) else {
        return Ok(());
    };
    let Some(chat) = chat_of(db, conversation)? else {
        return Ok(());
    };
    let kind = match event
        .r#type
        .and_then(|t| call_event::Type::try_from(t).ok())
    {
        Some(call_event::Type::AudioCall) => CallKind::Voice,
        Some(call_event::Type::VideoCall) => CallKind::Video,
        Some(call_event::Type::GroupCall | call_event::Type::AdHocCall) => CallKind::Group,
        _ => return Ok(()),
    };
    let outgoing = matches!(
        event
            .direction
            .and_then(|d| call_event::Direction::try_from(d).ok()),
        Some(call_event::Direction::Outgoing)
    );
    let outcome = match event
        .event
        .and_then(|e| call_event::Event::try_from(e).ok())
    {
        Some(call_event::Event::Accepted) => CallOutcome::Answered,
        Some(call_event::Event::NotAccepted) if outgoing => CallOutcome::NoAnswer,
        Some(call_event::Event::NotAccepted) => CallOutcome::Missed,
        Some(call_event::Event::Delete) => {
            db.run(|c| {
                c.execute(
                    "DELETE FROM messages WHERE chat_id = ?1 AND kind = 2 AND body LIKE ?2",
                    params![chat.to_text(), format!("call:{call_id}:%")],
                )
            })?;
            return Ok(());
        }
        _ => return Ok(()),
    };
    // It is no longer ringing here, if it was.
    db.run(|c| c.execute("DELETE FROM ringing WHERE call_id = ?1", [call_id as i64]))?;
    let line = CallLine {
        kind,
        outgoing,
        outcome,
        who: None,
    };
    correct_line(db, &chat, call_id, &line)?;
    put_line(db, &chat, call_id, at, &line)
}

/// A call message arrived. It is never answered. An offer makes the call ring
/// for up to a minute, unless it is older, or comes from someone blocked or
/// waiting for approval; the end of a call, or its answer elsewhere, stops it.
pub(crate) fn apply_message(
    db: &Db,
    sender: &ServiceId,
    sent_at: u64,
    now: u64,
    message: &CallMessage,
) -> Result<()> {
    let chat = ChatId::Contact(*sender);
    if let Some(offer) = &message.offer {
        let Some(call_id) = offer.id else {
            return Ok(());
        };
        let kind = match offer.r#type.and_then(|t| offer::Type::try_from(t).ok()) {
            Some(offer::Type::OfferVideoCall) => CallKind::Video,
            _ => CallKind::Voice,
        };
        let allowed = !crate::blocking::is_blocked(db, *sender, &chat)?
            && !crate::chats::is_request(db, &chat)?;
        if allowed && now.saturating_sub(sent_at) <= RINGS_FOR_MS {
            db.run(|c| {
                c.execute(
                    "INSERT OR IGNORE INTO ringing (call_id, chat_id, kind, since) VALUES (?1, ?2, ?3, ?4)",
                    params![call_id as i64, chat.to_text(), kind as u8, sent_at as i64],
                )
            })?;
        } else if allowed {
            // Too old to ring: it was missed, unless another device handled it,
            // which its own event will say.
            put_line(
                db,
                &chat,
                call_id,
                sent_at,
                &CallLine {
                    kind,
                    outgoing: false,
                    outcome: CallOutcome::Missed,
                    who: None,
                },
            )?;
        }
        return Ok(());
    }
    let ended = message
        .hangup
        .as_ref()
        .and_then(|hangup| hangup.id)
        .or(message.busy.as_ref().and_then(|busy| busy.id))
        .or(message.answer.as_ref().and_then(|answer| answer.id));
    if let Some(call_id) = ended {
        let handled_elsewhere = message.hangup.as_ref().is_some_and(|hangup| {
            matches!(
                hangup.r#type.and_then(|t| hangup::Type::try_from(t).ok()),
                Some(
                    hangup::Type::HangupAccepted
                        | hangup::Type::HangupDeclined
                        | hangup::Type::HangupBusy
                )
            )
        });
        let was_ringing = db.run(|c| {
            c.query_row(
                "SELECT kind FROM ringing WHERE call_id = ?1",
                [call_id as i64],
                |row| row.get::<_, u8>(0),
            )
            .optional()
        })?;
        db.run(|c| c.execute("DELETE FROM ringing WHERE call_id = ?1", [call_id as i64]))?;
        // The caller gave up before anyone answered: a missed call.
        if let (Some(kind), false) = (was_ringing, handled_elsewhere) {
            let kind = if kind == CallKind::Video as u8 {
                CallKind::Video
            } else {
                CallKind::Voice
            };
            put_line(
                db,
                &chat,
                call_id,
                sent_at,
                &CallLine {
                    kind,
                    outgoing: false,
                    outcome: CallOutcome::Missed,
                    who: None,
                },
            )?;
        }
    }
    Ok(())
}

/// Someone started a group call in a group the user is in.
pub(crate) fn group_call_started(
    db: &Db,
    chat: &ChatId,
    who: &ServiceId,
    era: &str,
    at: u64,
) -> Result<()> {
    let mut hash = 0_u64;
    for byte in era.bytes() {
        hash = hash
            .wrapping_mul(1_099_511_628_211)
            .wrapping_add(u64::from(byte));
    }
    put_line(
        db,
        chat,
        hash,
        at,
        &CallLine {
            kind: CallKind::Group,
            outgoing: false,
            outcome: CallOutcome::Started,
            who: Some(who.service_id_string()),
        },
    )
}

/// The calls ringing at `now`, for the quiet banner. A call that has rung for
/// a minute stops ringing and becomes a missed call.
pub fn ringing(db: &Db, now: u64) -> Result<Vec<Ringing>> {
    settle(db, now)?;
    let rows: Vec<(String, u8, i64)> = db.run(|c| {
        c.prepare("SELECT chat_id, kind, since FROM ringing ORDER BY since")?
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?
            .collect()
    })?;
    Ok(rows
        .into_iter()
        .map(|(chat_id, kind, since)| Ringing {
            chat_id,
            kind: if kind == CallKind::Video as u8 {
                CallKind::Video
            } else {
                CallKind::Voice
            },
            since: since as u64,
        })
        .collect())
}

/// Turns the calls that rang for a minute into missed calls.
pub fn settle(db: &Db, now: u64) -> Result<()> {
    let due: Vec<(i64, String, u8, i64)> = db.run(|c| {
        c.prepare("SELECT call_id, chat_id, kind, since FROM ringing WHERE since + ?1 <= ?2")?
            .query_map(params![RINGS_FOR_MS as i64, now as i64], |row| {
                Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
            })?
            .collect()
    })?;
    for (call_id, chat, kind, since) in due {
        let kind = if kind == CallKind::Video as u8 {
            CallKind::Video
        } else {
            CallKind::Voice
        };
        put_line(
            db,
            &ChatId::parse(&chat)?,
            call_id as u64,
            since as u64,
            &CallLine {
                kind,
                outgoing: false,
                outcome: CallOutcome::Missed,
                who: None,
            },
        )?;
        db.run(|c| c.execute("DELETE FROM ringing WHERE call_id = ?1", [call_id]))?;
    }
    Ok(())
}

/// The line a stored call event holds: `call:<id>:<kind>:<direction>:<outcome>:<who>`.
pub(crate) fn parse_body(body: &str) -> Option<CallLine> {
    let rest = body.strip_prefix("call:")?;
    let (_, line) = rest.split_once(':')?;
    CallLine::parse(line)
}

pub fn is_call_line(message: &messages::StoredMessage) -> bool {
    message.kind == MessageKind::Event && message.body.starts_with("call:")
}
