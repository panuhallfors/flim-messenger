// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

//! What a chat shows: its messages in order, grouped, with the line where the
//! unread ones start (decision 012). The apps draw it.

use crate::{
    Result,
    db::Db,
    messages::{self, ChatId, MessageKind, Reaction, StoredMessage},
};

/// Messages from the same person this close together are grouped.
const GROUP_WITHIN_MS: u64 = 3 * 60 * 1000;
const DAY_MS: i64 = 24 * 60 * 60 * 1000;

#[derive(Clone, PartialEq, Eq, uniffi::Record)]
pub struct TimelineEntry {
    pub message: StoredMessage,
    pub reactions: Vec<Reaction>,
    /// The first of a run from one person: the app shows the picture and name
    /// here, and the others close up.
    pub starts_group: bool,
    /// The first message of a day, where the app shows the date.
    pub starts_day: bool,
    /// The line "unread messages" goes above this one.
    pub unread_from_here: bool,
}

#[derive(Clone, PartialEq, Eq, uniffi::Record)]
pub struct Timeline {
    pub entries: Vec<TimelineEntry>,
    /// Where to open the chat: the first unread message, otherwise the end.
    pub open_at: u32,
    /// Whether there are older messages than these.
    pub more_before: bool,
}

/// The newest `limit` messages of a chat, oldest first. `utc_offset_seconds`
/// is the phone's, to tell where days change.
pub fn build(db: &Db, chat: &ChatId, limit: u32, utc_offset_seconds: i32) -> Result<Timeline> {
    let id = chat.to_text();
    let mut messages: Vec<StoredMessage> = db.run(|c| {
        c.prepare(&format!(
            "SELECT {} FROM messages WHERE chat_id = ?1 ORDER BY sent_at DESC, id DESC LIMIT ?2",
            messages::COLUMNS
        ))?
        .query_map(rusqlite::params![id, limit + 1], messages::from_row)?
        .collect()
    })?;
    let more_before = messages.len() > limit as usize;
    messages.truncate(limit as usize);
    messages.reverse();

    let first_unread = messages.iter().position(|message| {
        !message.outgoing && !message.read && message.kind != MessageKind::Event
    });
    let offset = i64::from(utc_offset_seconds) * 1000;
    let day = |at: u64| (at as i64 + offset).div_euclid(DAY_MS);

    let mut entries: Vec<TimelineEntry> = Vec::with_capacity(messages.len());
    for (index, message) in messages.into_iter().enumerate() {
        let previous = entries.last().map(|entry| &entry.message);
        let starts_day = previous.is_none_or(|before| day(before.sent_at) != day(message.sent_at));
        let starts_group = starts_day
            || message.kind == MessageKind::Event
            || previous.is_none_or(|before| {
                before.kind == MessageKind::Event
                    || before.sender != message.sender
                    || message.sent_at.saturating_sub(before.sent_at) > GROUP_WITHIN_MS
            });
        let reactions = messages::reactions(db, &message)?;
        entries.push(TimelineEntry {
            message,
            reactions,
            starts_group,
            starts_day,
            unread_from_here: first_unread == Some(index),
        });
    }
    Ok(Timeline {
        open_at: first_unread.unwrap_or(entries.len().saturating_sub(1)) as u32,
        entries,
        more_before,
    })
}
