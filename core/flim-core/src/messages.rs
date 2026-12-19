// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

//! Chats and messages as Flim stores them.

use libsignal_protocol::ServiceId;
use rusqlite::{OptionalExtension, params};

use crate::{Error, Result, db::Db, groups::MasterKey};

/// Who a chat is with.
#[derive(Clone, PartialEq, Eq)]
pub enum ChatId {
    Contact(ServiceId),
    Group(MasterKey),
}

impl ChatId {
    pub fn parse(text: &str) -> Result<Self> {
        let chat = match text.split_once(':') {
            Some(("c", id)) => ServiceId::parse_from_service_id_string(id).map(Self::Contact),
            Some(("g", key)) => hex::decode(key)
                .ok()
                .and_then(|key| key.try_into().ok())
                .map(Self::Group),
            _ => None,
        };
        chat.ok_or(Error::UnknownChat)
    }

    pub fn to_text(&self) -> String {
        match self {
            Self::Contact(id) => format!("c:{}", id.service_id_string()),
            Self::Group(key) => format!("g:{}", hex::encode(key)),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum MessageKind {
    Text,
    /// Something Flim cannot show yet (decision 013).
    Unsupported,
}

#[derive(Clone, PartialEq, Eq, uniffi::Record)]
pub struct StoredMessage {
    pub chat_id: String,
    pub sender: String,
    pub sent_at: u64,
    pub outgoing: bool,
    pub kind: MessageKind,
    pub body: String,
    /// The disappearing-message timer in seconds, 0 for none (decision 009).
    pub expires_in: u32,
    /// When the timer started, in milliseconds; none until a received message
    /// has been read.
    pub expire_start: Option<u64>,
}

/// Stores a message. Returns `false` if it was already there.
pub fn insert(db: &Db, message: &StoredMessage) -> Result<bool> {
    let added = db.run(|c| {
        c.execute(
            "INSERT OR IGNORE INTO messages
             (chat_id, sender, sent_at, outgoing, kind, body, expires_in, expire_start)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                message.chat_id,
                message.sender,
                message.sent_at as i64,
                message.outgoing,
                message.kind as u8,
                message.body,
                message.expires_in,
                message.expire_start.map(|start| start as i64)
            ],
        )
    })?;
    Ok(added > 0)
}

/// The newest messages, newest first.
pub fn recent(db: &Db, limit: u32) -> Result<Vec<StoredMessage>> {
    Ok(db.run(|c| {
        c.prepare(
            "SELECT chat_id, sender, sent_at, outgoing, kind, body, expires_in, expire_start
             FROM messages ORDER BY sent_at DESC LIMIT ?1",
        )?
        .query_map([limit], |row| {
            Ok(StoredMessage {
                chat_id: row.get(0)?,
                sender: row.get(1)?,
                sent_at: row.get::<_, i64>(2)? as u64,
                outgoing: row.get(3)?,
                kind: match row.get::<_, u8>(4)? {
                    0 => MessageKind::Text,
                    _ => MessageKind::Unsupported,
                },
                body: row.get(5)?,
                expires_in: row.get(6)?,
                expire_start: row.get::<_, Option<i64>>(7)?.map(|start| start as u64),
            })
        })?
        .collect()
    })?)
}

/// The chats that have been seen.
pub fn chats(db: &Db) -> Result<Vec<String>> {
    Ok(db.run(|c| {
        c.prepare("SELECT id FROM chats ORDER BY id")?
            .query_map([], |row| row.get(0))?
            .collect()
    })?)
}

/// The disappearing-message timer of a chat, in seconds, and its version.
pub fn expire_timer(db: &Db, chat: &ChatId) -> Result<(u32, u32)> {
    let id = chat.to_text();
    let timer = db.run(|c| {
        c.query_row(
            "SELECT expire_timer, expire_timer_version FROM chats WHERE id = ?1",
            [id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()
    })?;
    Ok(timer.unwrap_or((0, 1)))
}

/// Remembers a chat and the timer a message in it carried. An older version of
/// the timer does not replace a newer one.
pub fn saw_chat(db: &Db, chat: &ChatId, timer: u32, version: u32) -> Result<()> {
    db.run(|c| {
        c.execute(
            "INSERT INTO chats (id, expire_timer, expire_timer_version) VALUES (?1, ?2, ?3)
             ON CONFLICT (id) DO UPDATE SET expire_timer = ?2, expire_timer_version = ?3
             WHERE ?3 >= expire_timer_version",
            params![chat.to_text(), timer, version],
        )
    })?;
    Ok(())
}

/// Remembers that someone uses Flim (decision 021).
pub fn saw_flim_user(db: &Db, id: &ServiceId, at: u64, token: Option<&[u8]>) -> Result<()> {
    db.run(|c| {
        c.execute(
            "INSERT INTO flim_peers (service_id, last_seen, doorbell_token) VALUES (?1, ?2, ?3)
             ON CONFLICT (service_id) DO UPDATE SET last_seen = ?2,
             doorbell_token = COALESCE(?3, doorbell_token)",
            params![id.service_id_string(), at as i64, token],
        )
    })?;
    Ok(())
}

/// When someone last showed that they use Flim.
pub fn flim_user_seen(db: &Db, id: &ServiceId) -> Result<Option<u64>> {
    let id = id.service_id_string();
    Ok(db.run(|c| {
        c.query_row(
            "SELECT last_seen FROM flim_peers WHERE service_id = ?1",
            [id],
            |row| row.get::<_, i64>(0),
        )
        .optional()
        .map(|at| at.map(|at| at as u64))
    })?)
}

/// Removes the messages whose time has come, and returns how many went
/// (decision 009). Whatever hangs on a message (media, transcript, summary,
/// search entry) goes with it, through its foreign key. `now` is in
/// milliseconds.
pub fn expire(db: &Db, now: u64) -> Result<usize> {
    Ok(db.run(|c| {
        c.execute(
            "DELETE FROM messages WHERE expire_start IS NOT NULL
             AND expire_start + expires_in * 1000 <= ?1",
            [now as i64],
        )
    })?)
}

/// When the next message is due to go, in milliseconds, for scheduling.
pub fn next_expiry(db: &Db) -> Result<Option<u64>> {
    Ok(db.run(|c| {
        c.query_row(
            "SELECT MIN(expire_start + expires_in * 1000) FROM messages
             WHERE expire_start IS NOT NULL",
            [],
            |row| row.get::<_, Option<i64>>(0),
        )
        .map(|due| due.map(|due| due as u64))
    })?)
}

/// Starts the timers of the received messages of a chat up to `up_to` (a
/// message's `sent_at`), as they are read on this device.
pub fn start_timers_through(db: &Db, chat: &ChatId, up_to: u64, now: u64) -> Result<usize> {
    Ok(db.run(|c| {
        c.execute(
            "UPDATE messages SET expire_start = ?1
             WHERE chat_id = ?2 AND sent_at <= ?3 AND NOT outgoing
             AND expires_in > 0 AND expire_start IS NULL",
            params![now as i64, chat.to_text(), up_to as i64],
        )
    })?)
}

/// Starts the timer of one received message, read on another device.
pub fn start_timer_of(db: &Db, sender: &ServiceId, sent_at: u64, now: u64) -> Result<usize> {
    Ok(db.run(|c| {
        c.execute(
            "UPDATE messages SET expire_start = ?1
             WHERE sender = ?2 AND sent_at = ?3 AND NOT outgoing
             AND expires_in > 0 AND expire_start IS NULL",
            params![now as i64, sender.service_id_string(), sent_at as i64],
        )
    })?)
}

/// The time now, in milliseconds since 1970.
pub fn now() -> u64 {
    u64::try_from(chrono::Utc::now().timestamp_millis()).unwrap_or(0)
}
