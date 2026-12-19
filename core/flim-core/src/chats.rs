// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

//! The list of chats, what each one shows, and search (decision 010).

use libsignal_protocol::ServiceId;
use rusqlite::{OptionalExtension, params};

use crate::{
    Result,
    db::Db,
    messages::{self, ChatId, MessageKind, StoredMessage},
};

/// One row of the home screen. The core says what is true; the app words it
/// and picks the preview: the draft, a message request, a missed call or the
/// latest message, first match wins.
#[derive(Clone, PartialEq, Eq, uniffi::Record)]
pub struct ChatSummary {
    pub chat_id: String,
    /// The chat with the user's own account: its title is "Note to Self".
    pub note_to_self: bool,
    /// When it last had anything, in milliseconds: what the list is ordered by.
    pub activity: u64,
    pub latest: Option<StoredMessage>,
    pub draft: Option<String>,
    /// Messages from others that have not been read, here or elsewhere.
    pub unread: u32,
    /// Marked unread by hand, in Signal.
    pub marked_unread: bool,
    pub pinned: bool,
    pub muted: bool,
    /// Waiting for approval (decision 015).
    pub request: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum ChatFilter {
    All,
    Unread,
    Groups,
    Requests,
}

/// Gives a new chat its place, and makes the user's own chat the latest one
/// when linking has finished (decision 010). Does nothing if the chat is known,
/// so linking again keeps the order.
pub fn start_note_to_self(db: &Db, own: &ServiceId, at: u64) -> Result<()> {
    db.run(|c| {
        c.execute(
            "INSERT OR IGNORE INTO chats (id, first_activity, accepted) VALUES (?1, ?2, 1)",
            params![ChatId::Contact(*own).to_text(), at as i64],
        )
    })?;
    Ok(())
}

/// Whether the chat is waiting for the user to accept it.
pub fn is_request(db: &Db, chat: &ChatId) -> Result<bool> {
    Ok(db
        .run(|c| {
            c.query_row(
                "SELECT NOT accepted FROM chats WHERE id = ?1",
                [chat.to_text()],
                |row| row.get(0),
            )
            .optional()
        })?
        .unwrap_or(false))
}

/// Marks a chat as accepted, here, when the user did so or when another
/// device of the account did.
pub fn accepted(db: &Db, chat: &ChatId) -> Result<()> {
    db.run(|c| {
        c.execute(
            "INSERT INTO chats (id, accepted) VALUES (?1, 1)
             ON CONFLICT (id) DO UPDATE SET accepted = 1",
            [chat.to_text()],
        )
    })?;
    Ok(())
}

/// Removes a chat and what it holds, which is what deleting a message request
/// does, here and on the user's other devices (decision 015).
pub fn delete(db: &Db, chat: &ChatId) -> Result<()> {
    let id = chat.to_text();
    db.atomically(|c| {
        c.execute("DELETE FROM reactions WHERE chat_id = ?1", [&id])?;
        c.execute("DELETE FROM waiting_changes WHERE chat_id = ?1", [&id])?;
        c.execute("DELETE FROM messages WHERE chat_id = ?1", [&id])?;
        c.execute("DELETE FROM drafts WHERE chat_id = ?1", [&id])?;
        // The chat's own settings stay when it is the user's own: it is
        // always there. Others start again if someone writes.
        c.execute(
            "DELETE FROM chats WHERE id = ?1 AND first_activity IS NULL",
            [&id],
        )?;
        Ok(())
    })?;
    Ok(())
}

pub fn set_draft(db: &Db, chat: &ChatId, text: &str) -> Result<()> {
    db.run(|c| {
        if text.is_empty() {
            c.execute("DELETE FROM drafts WHERE chat_id = ?1", [chat.to_text()])
        } else {
            c.execute(
                "INSERT INTO drafts (chat_id, body) VALUES (?1, ?2)
                 ON CONFLICT (chat_id) DO UPDATE SET body = ?2",
                params![chat.to_text(), text],
            )
        }
    })?;
    Ok(())
}

pub fn draft(db: &Db, chat: &ChatId) -> Result<Option<String>> {
    Ok(db.run(|c| {
        c.query_row(
            "SELECT body FROM drafts WHERE chat_id = ?1",
            [chat.to_text()],
            |row| row.get(0),
        )
        .optional()
    })?)
}

struct Row {
    id: String,
    first_activity: Option<u64>,
    accepted: bool,
    pinned: Option<i64>,
    muted_until: u64,
    archived: bool,
    marked_unread: bool,
}

/// The chats to show, in order: pinned ones first in Signal's order, then the
/// most recent first. Archived chats are not in the list.
pub fn list(db: &Db, own: &ServiceId, filter: ChatFilter, now: u64) -> Result<Vec<ChatSummary>> {
    let own_chat = ChatId::Contact(*own).to_text();
    let rows: Vec<Row> = db.run(|c| {
        c.prepare(
            "SELECT id, first_activity, accepted, pinned, muted_until, archived, marked_unread
             FROM chats",
        )?
        .query_map([], |row| {
            Ok(Row {
                id: row.get(0)?,
                first_activity: row.get::<_, Option<i64>>(1)?.map(|at| at as u64),
                accepted: row.get(2)?,
                pinned: row.get(3)?,
                muted_until: row.get::<_, i64>(4)? as u64,
                archived: row.get(5)?,
                marked_unread: row.get(6)?,
            })
        })?
        .collect()
    })?;

    let mut chats = Vec::new();
    for row in rows {
        let latest = messages::latest_of(db, &row.id)?;
        // A chat without anything to show is not listed, except the user's own.
        if latest.is_none() && row.first_activity.is_none() {
            continue;
        }
        let unread = messages::unread_in(db, &row.id)?;
        let summary = ChatSummary {
            note_to_self: row.id == own_chat,
            activity: latest
                .as_ref()
                .map(|message| message.sent_at)
                .or(row.first_activity)
                .unwrap_or(0),
            draft: draft(db, &ChatId::parse(&row.id)?)?,
            marked_unread: row.marked_unread,
            pinned: row.pinned.is_some(),
            muted: row.muted_until > now,
            request: !row.accepted,
            chat_id: row.id.clone(),
            latest,
            unread,
        };
        let shown = match filter {
            ChatFilter::All => !row.archived,
            ChatFilter::Unread => !row.archived && (summary.unread > 0 || summary.marked_unread),
            ChatFilter::Groups => !row.archived && summary.chat_id.starts_with("g:"),
            ChatFilter::Requests => summary.request,
        };
        if shown {
            chats.push((row.pinned, summary));
        }
    }
    chats.sort_by(|(a_pin, a), (b_pin, b)| {
        // Pinned first, in the order Signal gives; then newest first.
        match (a_pin, b_pin) {
            (Some(a), Some(b)) => a.cmp(b),
            (Some(_), None) => std::cmp::Ordering::Less,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            (None, None) => b.activity.cmp(&a.activity),
        }
        .then_with(|| a.chat_id.cmp(&b.chat_id))
    });
    Ok(chats.into_iter().map(|(_, summary)| summary).collect())
}

/// Whether any chat is waiting for approval, which shows the Requests filter.
pub fn has_requests(db: &Db) -> Result<bool> {
    Ok(db.run(|c| {
        c.query_row(
            "SELECT EXISTS (SELECT 1 FROM chats WHERE NOT accepted
             AND EXISTS (SELECT 1 FROM messages WHERE chat_id = chats.id))",
            [],
            |row| row.get(0),
        )
    })?)
}

/// What a search found.
#[derive(Clone, PartialEq, Eq, uniffi::Record)]
pub struct SearchResults {
    /// Chats whose person or group matches, by the id shown for it.
    pub chats: Vec<String>,
    /// Messages, newest first.
    pub messages: Vec<StoredMessage>,
}

/// Looks for what was said. Archived chats are included. A word typed so far
/// finds words that start with it.
pub fn search(db: &Db, text: &str, limit: u32) -> Result<Vec<StoredMessage>> {
    let words: Vec<String> = text
        .split_whitespace()
        .map(|word| format!("\"{}\"*", word.replace('"', "\"\"")))
        .collect();
    if words.is_empty() {
        return Ok(Vec::new());
    }
    let query = words.join(" ");
    let ids: Vec<i64> = db.run(|c| {
        c.prepare(
            "SELECT m.id FROM message_search s JOIN messages m ON m.id = s.rowid
             WHERE message_search MATCH ?1 AND m.kind = 0 AND NOT m.deleted
             ORDER BY m.sent_at DESC LIMIT ?2",
        )?
        .query_map(params![query, limit], |row| row.get(0))?
        .collect()
    })?;
    let mut found = Vec::new();
    for id in ids {
        if let Some(message) = messages::get(db, id)? {
            found.push(message);
        }
    }
    Ok(found)
}

pub fn is_event(message: &StoredMessage) -> bool {
    message.kind == MessageKind::Event
}
