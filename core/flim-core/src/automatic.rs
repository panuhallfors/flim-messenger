// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

//! Who uses Flim, and answering automatically (decision 021). One hidden
//! message goes back when a message with the field arrives and either it is the
//! first from that person, or this Flim has sent the field in that chat for 60
//! days. Both sides are then ready after one message.

use libsignal_protocol::ServiceId;
use prost::Message;
use rand::Rng;
use rusqlite::params;

use crate::{Result, client::Client, db::Db, flim_data::FlimData, messages::ChatId};

const DAY_MS: u64 = 24 * 60 * 60 * 1000;
/// A person counts as a Flim user this long after the latest message with the field.
pub const USER_FOR_MS: u64 = 90 * DAY_MS;
/// A chat in which nothing with the field was sent for this long gets an answer.
pub const SILENT_FOR_MS: u64 = 60 * DAY_MS;
/// In a group the answer waits up to this long, at random.
pub const GROUP_WAIT_MS: u64 = 5 * 60 * 1000;

/// Whether someone has shown within 90 days that they use Flim.
pub fn is_flim_user(db: &Db, id: &ServiceId, now: u64) -> Result<bool> {
    Ok(crate::messages::flim_user_seen(db, id)?
        .is_some_and(|seen| now.saturating_sub(seen) <= USER_FOR_MS))
}

/// Whether a chat counts as one with Flim in it: a direct chat when the person
/// does, a group only if every other member does.
pub fn chat_uses_flim(db: &Db, chat: &ChatId, members: &[ServiceId], now: u64) -> Result<bool> {
    match chat {
        ChatId::Contact(id) => is_flim_user(db, id, now),
        ChatId::Group(_) => {
            if members.is_empty() {
                return Ok(false);
            }
            for member in members {
                if !is_flim_user(db, member, now)? {
                    return Ok(false);
                }
            }
            Ok(true)
        }
    }
}

/// This Flim has sent the field in a chat now.
pub(crate) fn sent_field(db: &Db, chat: &ChatId, now: u64) -> Result<()> {
    db.run(|c| {
        c.execute(
            "INSERT INTO field_sent (chat_id, at) VALUES (?1, ?2)
             ON CONFLICT (chat_id) DO UPDATE SET at = ?2",
            params![chat.to_text(), now as i64],
        )
    })?;
    Ok(())
}

/// A message with the field arrived. `first` is whether this is the first one
/// from that person. Decides whether to answer, and queues the answer.
pub(crate) fn arrived(
    db: &Db,
    chat: &ChatId,
    data: &FlimData,
    first: bool,
    now: u64,
) -> Result<()> {
    // An automatic answer is never answered.
    if data.automatic
        || crate::chats::is_request(db, chat)?
        || crate::blocking::is_chat_blocked(db, chat)?
    {
        return Ok(());
    }
    let last: Option<i64> = db.run(|c| {
        use rusqlite::OptionalExtension;
        c.query_row(
            "SELECT at FROM field_sent WHERE chat_id = ?1",
            [chat.to_text()],
            |row| row.get(0),
        )
        .optional()
    })?;
    let silent = last.is_none_or(|at| now.saturating_sub(at as u64) >= SILENT_FOR_MS);
    if !(first || silent) {
        return Ok(());
    }
    let wait = match chat {
        ChatId::Contact(_) => 0,
        ChatId::Group(_) => rand::rng().random_range(0..=GROUP_WAIT_MS),
    };
    db.run(|c| {
        c.execute(
            "INSERT OR IGNORE INTO automatic_answers (chat_id, queued_at, due) VALUES (?1, ?2, ?3)",
            params![chat.to_text(), now as i64, (now + wait) as i64],
        )
    })?;
    Ok(())
}

/// The chats whose answer is due. An answer is dropped if the chat is no
/// longer accepted, or in a group if the user has written there since it was
/// queued, because that message carries the field.
pub fn due(db: &Db, now: u64) -> Result<Vec<ChatId>> {
    let rows: Vec<(String, i64)> = db.run(|c| {
        c.prepare("SELECT chat_id, queued_at FROM automatic_answers WHERE due <= ?1 ORDER BY due")?
            .query_map([now as i64], |row| Ok((row.get(0)?, row.get(1)?)))?
            .collect()
    })?;
    let mut out = Vec::new();
    for (text, queued_at) in rows {
        let chat = ChatId::parse(&text)?;
        let wrote_since: bool = db.run(|c| {
            c.query_row(
                "SELECT EXISTS (SELECT 1 FROM messages WHERE chat_id = ?1 AND outgoing = 1 AND received_at >= ?2)",
                params![text, queued_at],
                |row| row.get(0),
            )
        })?;
        let ok = !crate::chats::is_request(db, &chat)?
            && !crate::blocking::is_chat_blocked(db, &chat)?
            && !(matches!(chat, ChatId::Group(_)) && wrote_since);
        if ok {
            out.push(chat);
        } else {
            done(db, &chat)?;
        }
    }
    Ok(out)
}

pub(crate) fn done(db: &Db, chat: &ChatId) -> Result<()> {
    db.run(|c| {
        c.execute(
            "DELETE FROM automatic_answers WHERE chat_id = ?1",
            [chat.to_text()],
        )
    })?;
    Ok(())
}

/// Sends the answers that are due: a hidden message with the field, marked as
/// automatic, with this chat's token. One that cannot be sent is dropped, as
/// the next message with the field asks again.
pub async fn send_due(client: &mut Client, now: u64) -> Result<()> {
    for chat in due(&client.db, now)? {
        let mut data = FlimData::new();
        data.automatic = true;
        data.doorbell_token = crate::doorbell::token_for_sending(&client.db, &chat)?;
        let _ = crate::doorbell::sync(client).await;
        let sent = crate::send::send_hidden_field(client, &chat, data.encode_to_vec()).await;
        done(&client.db, &chat)?;
        if sent.is_ok() {
            sent_field(&client.db, &chat, now)?;
        }
    }
    Ok(())
}
