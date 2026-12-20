// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

//! Chats and messages as Flim stores them.

use libsignal_protocol::ServiceId;
use rusqlite::{OptionalExtension, params};

use crate::{Error, Result, db::Db, groups::MasterKey, link_preview::Preview};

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
    /// A quiet line in the chat, such as a changed timer: the body names it
    /// (see [`crate::conversation::Event`]).
    Event,
    /// A poll: the body is its question (decision 016).
    Poll,
    /// A contact card: the body is the name (decision 016).
    Contact,
}

impl MessageKind {
    fn from_code(code: u8) -> Self {
        match code {
            0 => Self::Text,
            1 => Self::Unsupported,
            3 => Self::Poll,
            4 => Self::Contact,
            _ => Self::Event,
        }
    }
}

/// Where one of the user's own messages stands (decision 012).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, uniffi::Enum)]
pub enum MessageState {
    /// Written, and not yet accepted by Signal.
    Sending = 0,
    Sent = 1,
    Delivered = 2,
    Read = 3,
    /// Could not be sent: "Not sent", with "Try again".
    Failed = 4,
}

impl MessageState {
    pub(crate) fn from_code(code: u8) -> Self {
        match code {
            0 => Self::Sending,
            1 => Self::Sent,
            2 => Self::Delivered,
            3 => Self::Read,
            _ => Self::Failed,
        }
    }
}

/// The message a reply answers, as it was when the reply was written.
#[derive(Clone, PartialEq, Eq, uniffi::Record)]
pub struct Quote {
    pub author: String,
    pub sent_at: u64,
    pub body: String,
}

#[derive(Clone, PartialEq, Eq, uniffi::Record)]
pub struct StoredMessage {
    /// Local number, in the order messages were stored.
    pub id: i64,
    pub chat_id: String,
    pub sender: String,
    /// When it was sent: with the sender, what names a message on Signal.
    pub sent_at: u64,
    /// When this phone got it.
    pub received_at: u64,
    pub outgoing: bool,
    pub kind: MessageKind,
    pub body: String,
    /// The disappearing-message timer in seconds, 0 for none (decision 009).
    pub expires_in: u32,
    /// When the timer started, in milliseconds; none until a received message
    /// has been read.
    pub expire_start: Option<u64>,
    /// Of the user's own messages; received ones are `Sent`.
    pub state: MessageState,
    pub quote: Option<Quote>,
    /// Photos, videos, files and voice messages.
    pub attachments: Vec<crate::attachments::Attachment>,
    /// Opened once, then gone, on all the user's devices.
    pub view_once: bool,
    /// What the first link of the message looks like.
    pub preview: Option<Preview>,
    pub edited: bool,
    /// Deleted for everyone: "This message was deleted".
    pub deleted: bool,
    /// A received message the user has read, here or on another device.
    pub read: bool,
}

#[derive(Clone, PartialEq, Eq, uniffi::Record)]
pub struct Reaction {
    pub reactor: String,
    pub emoji: String,
}

pub(crate) const COLUMNS: &str = "id, chat_id, sender, sent_at, received_at, outgoing, kind, body, \
     expires_in, expire_start, state, quote_author, quote_sent_at, quote_body, edited, deleted, read, \
     preview_url, preview_title, preview_description, view_once, \
     (SELECT json_group_array(json_object('id', id, 'content_type', content_type, \
        'file_name', file_name, 'size', size, 'flags', flags, 'width', width, 'height', height, \
        'caption', caption, 'state', state, 'played', played)) \
      FROM (SELECT * FROM attachments WHERE message_id = messages.id ORDER BY position))";

pub(crate) fn from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<StoredMessage> {
    let quote_author: Option<String> = row.get(11)?;
    Ok(StoredMessage {
        id: row.get(0)?,
        chat_id: row.get(1)?,
        sender: row.get(2)?,
        sent_at: row.get::<_, i64>(3)? as u64,
        received_at: row.get::<_, i64>(4)? as u64,
        outgoing: row.get(5)?,
        kind: MessageKind::from_code(row.get(6)?),
        body: row.get(7)?,
        expires_in: row.get(8)?,
        expire_start: row.get::<_, Option<i64>>(9)?.map(|start| start as u64),
        state: MessageState::from_code(row.get(10)?),
        quote: match quote_author {
            Some(author) => Some(Quote {
                author,
                sent_at: row.get::<_, i64>(12)? as u64,
                body: row.get(13)?,
            }),
            None => None,
        },
        edited: row.get(14)?,
        deleted: row.get(15)?,
        read: row.get(16)?,
        view_once: row.get(20)?,
        attachments: crate::attachments::parse_listed(&row.get::<_, String>(21)?),
        preview: match row.get::<_, Option<String>>(17)? {
            Some(url) => Some(Preview {
                url,
                title: row.get(18)?,
                description: row.get(19)?,
            }),
            None => None,
        },
    })
}

/// Stores a message, with what arrived of it if Flim cannot show it yet.
/// Returns its number, or `None` if it was already there.
pub fn insert(db: &Db, message: &StoredMessage, original: Option<&[u8]>) -> Result<Option<i64>> {
    let id = db.run(|c| {
        // A group is joined, so it needs no approval; a person who has not been
        // written to does (decision 015). Writing to someone accepts them.
        c.execute(
            "INSERT INTO chats (id, accepted) VALUES (?1, ?2)
             ON CONFLICT (id) DO UPDATE SET accepted = accepted OR ?2",
            params![
                message.chat_id,
                message.outgoing || message.chat_id.starts_with("g:")
            ],
        )?;
        let added = c.execute(
            "INSERT OR IGNORE INTO messages
             (chat_id, sender, sent_at, received_at, outgoing, kind, body, expires_in,
              expire_start, state, quote_author, quote_sent_at, quote_body, edited, deleted,
              read, original, preview_url, preview_title, preview_description, view_once)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17,
                     ?18, ?19, ?20, ?21)",
            params![
                message.chat_id,
                message.sender,
                message.sent_at as i64,
                message.received_at as i64,
                message.outgoing,
                message.kind as u8,
                message.body,
                message.expires_in,
                message.expire_start.map(|start| start as i64),
                message.state as u8,
                message.quote.as_ref().map(|quote| &quote.author),
                message.quote.as_ref().map(|quote| quote.sent_at as i64),
                message.quote.as_ref().map(|quote| &quote.body),
                message.edited,
                message.deleted,
                message.read,
                original,
                message.preview.as_ref().map(|preview| &preview.url),
                message.preview.as_ref().map(|preview| &preview.title),
                message.preview.as_ref().map(|preview| &preview.description),
                message.view_once,
            ],
        )?;
        Ok((added > 0).then(|| c.last_insert_rowid()))
    })?;
    if id.is_some() {
        crate::conversation::apply_waiting(db, message)?;
    }
    Ok(id)
}

/// The latest message of a chat, whatever it is.
pub fn latest_of(db: &Db, chat: &str) -> Result<Option<StoredMessage>> {
    Ok(db.run(|c| {
        c.query_row(
            &format!(
                "SELECT {COLUMNS} FROM messages WHERE chat_id = ?1
                 ORDER BY sent_at DESC, id DESC LIMIT 1"
            ),
            [chat],
            from_row,
        )
        .optional()
    })?)
}

/// How many messages from others in a chat are not read yet.
pub fn unread_in(db: &Db, chat: &str) -> Result<u32> {
    Ok(db.run(|c| {
        c.query_row(
            "SELECT COUNT(*) FROM messages WHERE chat_id = ?1 AND NOT outgoing AND NOT read
             AND NOT deleted",
            [chat],
            |row| row.get(0),
        )
    })?)
}

/// The messages that are waiting to be sent, oldest first.
pub fn sending(db: &Db) -> Result<Vec<StoredMessage>> {
    Ok(db.run(|c| {
        c.prepare(&format!(
            "SELECT {COLUMNS} FROM messages WHERE outgoing AND state = 0 ORDER BY sent_at, id"
        ))?
        .query_map([], from_row)?
        .collect()
    })?)
}

/// Records how far a message of the user's has got. `timer` is what was sent,
/// and it runs from when Signal accepted the message: one that is waiting or
/// was not sent does not disappear.
pub fn set_state(db: &Db, id: i64, state: MessageState, timer: u32) -> Result<()> {
    db.run(|c| {
        c.execute(
            "UPDATE messages SET state = ?1, expires_in = ?2,
             expire_start = CASE WHEN ?2 > 0 AND ?1 = 1 THEN ?4 END
             WHERE id = ?3 AND state = 0",
            params![state as u8, timer, id, now() as i64],
        )
    })?;
    Ok(())
}

/// Makes a message that was not sent wait to be sent again.
pub fn retry(db: &Db, id: i64) -> Result<()> {
    let changed = db.run(|c| {
        c.execute(
            "UPDATE messages SET state = 0 WHERE id = ?1 AND outgoing AND state = 4",
            [id],
        )
    })?;
    if changed == 0 {
        return Err(crate::Error::Invalid("this message did not fail"));
    }
    Ok(())
}

/// One message by what names it on Signal.
pub fn find(db: &Db, chat: &str, sender: &str, sent_at: u64) -> Result<Option<StoredMessage>> {
    Ok(db.run(|c| {
        c.query_row(
            &format!(
                "SELECT {COLUMNS} FROM messages WHERE chat_id = ?1 AND sender = ?2 AND sent_at = ?3"
            ),
            params![chat, sender, sent_at as i64],
            from_row,
        )
        .optional()
    })?)
}

/// One message by its local number.
pub fn get(db: &Db, id: i64) -> Result<Option<StoredMessage>> {
    Ok(db.run(|c| {
        c.query_row(
            &format!("SELECT {COLUMNS} FROM messages WHERE id = ?1"),
            [id],
            from_row,
        )
        .optional()
    })?)
}

/// The newest messages of all chats, newest first.
pub fn recent(db: &Db, limit: u32) -> Result<Vec<StoredMessage>> {
    Ok(db.run(|c| {
        c.prepare(&format!(
            "SELECT {COLUMNS} FROM messages ORDER BY sent_at DESC, id DESC LIMIT ?1"
        ))?
        .query_map([limit], from_row)?
        .collect()
    })?)
}

/// Who reacted to a message, and how.
pub fn reactions(db: &Db, message: &StoredMessage) -> Result<Vec<Reaction>> {
    Ok(db.run(|c| {
        c.prepare(
            "SELECT reactor, emoji FROM reactions
             WHERE chat_id = ?1 AND target_author = ?2 AND target_sent_at = ?3 ORDER BY at, reactor",
        )?
        .query_map(
            params![message.chat_id, message.sender, message.sent_at as i64],
            |row| {
                Ok(Reaction {
                    reactor: row.get(0)?,
                    emoji: row.get(1)?,
                })
            },
        )?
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
pub fn saw_flim_user(db: &Db, id: &ServiceId, at: u64) -> Result<()> {
    db.run(|c| {
        c.execute(
            "INSERT INTO flim_peers (service_id, last_seen) VALUES (?1, ?2)
             ON CONFLICT (service_id) DO UPDATE SET last_seen = MAX(last_seen, ?2)",
            params![id.service_id_string(), at as i64],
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

/// How old a brief may be that has no voice message: one may come first.
const BRIEF_ALONE_MS: u64 = 24 * 60 * 60 * 1000;

/// Removes the messages whose time has come, and returns how many went
/// (decision 009). Whatever hangs on a message (media, transcript, summary,
/// search entry) goes with it, through its foreign key. `now` is in
/// milliseconds.
pub fn expire(db: &Db, now: u64) -> Result<usize> {
    const DUE: &str = "expire_start IS NOT NULL AND expire_start + expires_in * 1000 <= ?1";
    Ok(db.atomically(|c| {
        c.execute(
            &format!(
                "DELETE FROM reactions WHERE EXISTS (SELECT 1 FROM messages m
                 WHERE m.chat_id = reactions.chat_id AND m.sender = reactions.target_author
                 AND m.sent_at = reactions.target_sent_at AND m.{DUE})"
            ),
            [now as i64],
        )?;
        // A brief that came for a voice message that was already gone.
        c.execute(
            "DELETE FROM briefs WHERE sent_at < ?1 AND NOT EXISTS (SELECT 1 FROM messages m
             WHERE m.chat_id = briefs.chat_id AND m.sender = briefs.sender
             AND m.sent_at = briefs.sent_at)",
            [now.saturating_sub(BRIEF_ALONE_MS) as i64],
        )?;
        c.execute(&format!("DELETE FROM messages WHERE {DUE}"), [now as i64])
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
            "UPDATE messages SET read = 1,
             expire_start = CASE WHEN expires_in > 0 AND expire_start IS NULL THEN ?1 ELSE expire_start END
             WHERE chat_id = ?2 AND sent_at <= ?3 AND NOT outgoing AND (NOT read OR
             (expires_in > 0 AND expire_start IS NULL))",
            params![now as i64, chat.to_text(), up_to as i64],
        )
    })?)
}

/// Marks the received messages of a chat read up to `up_to`, and returns the
/// ones that were not read before, as sender and time.
pub fn mark_read(db: &Db, chat: &ChatId, up_to: u64, now: u64) -> Result<Vec<(String, u64)>> {
    let unread: Vec<(String, u64)> = db.run(|c| {
        c.prepare(
            "SELECT sender, sent_at FROM messages WHERE chat_id = ?1 AND sent_at <= ?2
             AND NOT outgoing AND NOT read AND kind != 2 ORDER BY sent_at",
        )?
        .query_map(params![chat.to_text(), up_to as i64], |row| {
            Ok((row.get(0)?, row.get::<_, i64>(1)? as u64))
        })?
        .collect()
    })?;
    start_timers_through(db, chat, up_to, now)?;
    Ok(unread)
}

/// Starts the timer of one received message, read on another device.
pub fn start_timer_of(db: &Db, sender: &ServiceId, sent_at: u64, now: u64) -> Result<usize> {
    Ok(db.run(|c| {
        c.execute(
            "UPDATE messages SET read = 1,
             expire_start = CASE WHEN expires_in > 0 AND expire_start IS NULL THEN ?1 ELSE expire_start END
             WHERE sender = ?2 AND sent_at = ?3 AND NOT outgoing AND (NOT read OR
             (expires_in > 0 AND expire_start IS NULL))",
            params![now as i64, sender.service_id_string(), sent_at as i64],
        )
    })?)
}

/// The time now, in milliseconds since 1970.
pub fn now() -> u64 {
    u64::try_from(chrono::Utc::now().timestamp_millis()).unwrap_or(0)
}
