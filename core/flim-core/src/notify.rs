// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

//! What deserves a notification (decision 020). The core decides, once, and
//! the app shows. A notice is written in the same transaction as what it is
//! about, so a stopped app neither loses one nor shows one twice.

use rusqlite::{OptionalExtension, params};

use crate::{
    Result,
    contacts::{self, Title},
    db::Db,
    messages::{self, ChatId, MessageKind},
};

/// A message older than this when it is first fetched is counted as unread but
/// does not alert.
pub const TOO_OLD_MS: u64 = 24 * 60 * 60 * 1000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum NoticeKind {
    Message,
    /// Someone new who is waiting for approval: no text.
    Request,
    Reaction,
    MissedCall,
}

// No `Debug`: it holds names, which are never logged.
#[derive(Clone, PartialEq, Eq, uniffi::Record)]
pub struct Notice {
    /// The same notice has the same key, so the app can replace or remove it.
    pub key: String,
    pub kind: NoticeKind,
    pub chat_id: String,
    pub message_id: Option<i64>,
    /// Who wrote, and the group's name if there is one.
    pub sender: Title,
    pub group: Option<String>,
    /// The text, or `None` where it must not be shown: a request, a message
    /// Flim cannot show, and the summary or transcript of a voice message.
    pub body: Option<String>,
    /// A voice message: the app shows a microphone.
    pub voice: bool,
    /// The title of a voice message, if it has one yet. Never the summary or
    /// the transcript.
    pub title: Option<String>,
    pub emoji: Option<String>,
    pub at: u64,
}

const WAITING: i64 = 0;
const SHOWN: i64 = 1;
/// Judged and not shown: kept so that it is not judged again.
const SKIPPED: i64 = 2;

fn add(
    db: &Db,
    key: &str,
    kind: NoticeKind,
    chat: &ChatId,
    message_id: Option<i64>,
    emoji: Option<&str>,
    at: u64,
) -> Result<()> {
    db.run(|c| {
        c.execute(
            "INSERT OR IGNORE INTO notices (key, kind, chat_id, message_id, emoji, at, state)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                key,
                kind as u8,
                chat.to_text(),
                message_id,
                emoji,
                at as i64,
                WAITING
            ],
        )
    })?;
    Ok(())
}

/// A new message from someone else.
pub(crate) fn message(db: &Db, message: &messages::StoredMessage) -> Result<()> {
    if message.outgoing || message.kind == MessageKind::Event {
        return Ok(());
    }
    let chat = ChatId::parse(&message.chat_id)?;
    let kind = if crate::chats::is_request(db, &chat)? {
        NoticeKind::Request
    } else {
        NoticeKind::Message
    };
    add(
        db,
        &format!("m:{}", message.id),
        kind,
        &chat,
        Some(message.id),
        None,
        message.sent_at,
    )
}

/// Someone reacted to a message of the user's own, and the user wants to hear
/// of reactions (decision 019).
pub(crate) fn reaction(
    db: &Db,
    chat: &ChatId,
    reactor: &str,
    target_sent_at: u64,
    emoji: &str,
    at: u64,
) -> Result<()> {
    let own = crate::account::Account::require(db)?
        .aci()
        .service_id_string();
    // The user's own, from another device, is no news.
    if reactor == own || !crate::settings::get(db)?.reaction_notifications {
        return Ok(());
    }
    let own_message: Option<i64> = db.run(|c| {
        c.query_row(
            "SELECT id FROM messages WHERE chat_id = ?1 AND sent_at = ?2 AND outgoing = 1",
            params![chat.to_text(), target_sent_at as i64],
            |row| row.get(0),
        )
        .optional()
    })?;
    let Some(id) = own_message else { return Ok(()) };
    add(
        db,
        &format!("r:{id}:{reactor}:{at}"),
        NoticeKind::Reaction,
        chat,
        Some(id),
        Some(emoji),
        at,
    )
}

/// A call that was missed, once. `line` is its line in the chat.
pub(crate) fn missed_call(
    db: &Db,
    chat: &ChatId,
    call_id: u64,
    line: Option<i64>,
    at: u64,
) -> Result<()> {
    add(
        db,
        &format!("c:{call_id}"),
        NoticeKind::MissedCall,
        chat,
        line,
        None,
        at,
    )
}

enum Judged {
    Show(Box<Notice>),
    Skip,
    /// Not yet: a voice message is waiting for its title.
    Wait,
}

/// Is there a reason not to alert for this?
fn judge(db: &Db, row: Row, now: u64) -> Result<Judged> {
    let chat = ChatId::parse(&row.chat_id)?;
    let muted: bool = db.run(|c| {
        c.query_row(
            "SELECT muted_until > ?2 FROM chats WHERE id = ?1",
            params![row.chat_id, now as i64],
            |r| r.get(0),
        )
        .optional()
        .map(Option::unwrap_or_default)
    })?;
    if muted || now.saturating_sub(row.at) > TOO_OLD_MS {
        return Ok(Judged::Skip);
    }
    let message = match row.message_id {
        Some(id) => match messages::get(db, id)? {
            // Gone, read somewhere else or expired before it could ring.
            Some(message)
                if !message.deleted && (row.kind == NoticeKind::Reaction || !message.read) =>
            {
                Some(message)
            }
            _ => return Ok(Judged::Skip),
        },
        None => None,
    };
    let (title, waits) = match &message {
        Some(message) if row.kind == NoticeKind::Message && is_voice(message) => {
            crate::briefs::for_notice(db, message, now)?
        }
        _ => (None, false),
    };
    if waits && title.is_none() {
        return Ok(Judged::Wait);
    }
    let (sender, group) = match &chat {
        ChatId::Group(_) => (
            message
                .as_ref()
                .map(|m| contacts::title(db, &sender_chat(reactor(&row).unwrap_or(&m.sender))))
                .transpose()?
                .unwrap_or(Title {
                    name: None,
                    number: None,
                }),
            contacts::title(db, &chat)?.name,
        ),
        ChatId::Contact(_) => (contacts::title(db, &chat)?, None),
    };
    let body = match (&message, row.kind) {
        (Some(message), NoticeKind::Message) if message.kind == MessageKind::Text => {
            Some(message.body.clone())
        }
        _ => None,
    };
    let voice = message.as_ref().is_some_and(is_voice);
    // The text of a voice message is its title, and nothing else is shown.
    let body = if voice { None } else { body };
    Ok(Judged::Show(Box::new(Notice {
        key: row.key,
        kind: row.kind,
        chat_id: row.chat_id,
        message_id: row.message_id,
        sender,
        group,
        body,
        voice,
        title,
        emoji: row.emoji,
        at: row.at,
    })))
}

fn is_voice(message: &messages::StoredMessage) -> bool {
    message.attachments.iter().any(|file| file.voice_message)
}

/// Who reacted, which is in the key that [`reaction`] makes.
fn reactor(row: &Row) -> Option<&str> {
    let (person, _) = row
        .key
        .strip_prefix("r:")?
        .split_once(':')?
        .1
        .rsplit_once(':')?;
    Some(person)
}

fn sender_chat(sender: &str) -> ChatId {
    match libsignal_protocol::ServiceId::parse_from_service_id_string(sender) {
        Some(id) => ChatId::Contact(id),
        None => ChatId::Contact(libsignal_protocol::ServiceId::from(
            libsignal_core::Aci::from(uuid::Uuid::nil()),
        )),
    }
}

struct Row {
    key: String,
    kind: NoticeKind,
    chat_id: String,
    message_id: Option<i64>,
    emoji: Option<String>,
    at: u64,
}

fn rows(db: &Db, state: i64) -> Result<Vec<Row>> {
    Ok(db.run(|c| {
        c.prepare("SELECT key, kind, chat_id, message_id, emoji, at FROM notices WHERE state = ?1 ORDER BY at")?
            .query_map([state], |row| {
                Ok(Row {
                    key: row.get(0)?,
                    kind: match row.get::<_, u8>(1)? {
                        1 => NoticeKind::Request,
                        2 => NoticeKind::Reaction,
                        3 => NoticeKind::MissedCall,
                        _ => NoticeKind::Message,
                    },
                    chat_id: row.get(2)?,
                    message_id: row.get(3)?,
                    emoji: row.get(4)?,
                    at: row.get::<_, i64>(5)? as u64,
                })
            })?
            .collect()
    })?)
}

/// The notices to show now. Each is returned once: it is then marked as shown,
/// so the same message never rings twice. What has a reason not to alert is
/// marked too and not returned. `open_chat` is the chat on the screen, whose
/// messages do not notify.
pub fn due(db: &Db, now: u64, open_chat: Option<&str>) -> Result<Vec<Notice>> {
    let mut out = Vec::new();
    for row in rows(db, WAITING)? {
        let key = row.key.clone();
        let in_open_chat = open_chat == Some(row.chat_id.as_str());
        let notice = match judge(db, row, now)? {
            Judged::Wait => continue,
            Judged::Show(notice) if !in_open_chat => Some(*notice),
            _ => None,
        };
        let state = if notice.is_some() { SHOWN } else { SKIPPED };
        // The app and its notification extension may both ask: one of them gets it.
        let mine = db.run(|c| {
            c.execute(
                "UPDATE notices SET state = ?2 WHERE key = ?1 AND state = ?3",
                params![key, state, WAITING],
            )
        })? == 1;
        if mine {
            out.extend(notice);
        }
    }
    Ok(out)
}

/// The keys of shown notices that should go: their message was read on any of
/// the user's devices, deleted for everyone, or has expired. They are forgotten.
pub fn withdrawn(db: &Db) -> Result<Vec<String>> {
    let mut gone = Vec::new();
    for row in rows(db, SHOWN)? {
        let Some(id) = row.message_id else { continue };
        let still = messages::get(db, id)?
            .is_some_and(|m| !m.deleted && (row.kind == NoticeKind::Reaction || !m.read));
        if !still {
            gone.push(row.key);
        }
    }
    db.run(|c| {
        for key in &gone {
            c.execute("DELETE FROM notices WHERE key = ?1", [key])?;
        }
        Ok(())
    })?;
    Ok(gone)
}

/// Forgets notices that are old and shown, so the table stays small.
pub fn tidy(db: &Db, now: u64) -> Result<()> {
    db.run(|c| {
        c.execute(
            "DELETE FROM notices WHERE state != ?1 AND at + ?2 < ?3",
            params![WAITING, (TOO_OLD_MS * 7) as i64, now as i64],
        )
    })?;
    Ok(())
}
