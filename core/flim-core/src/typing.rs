// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

//! Who is typing now, and telling others that the user is (decision 019).

use libsignal_protocol::ServiceId;
use libsignal_service::proto::{TypingMessage, typing_message::Action};
use rusqlite::params;

use crate::{Result, db::Db, groups, messages::ChatId};

/// Someone who started typing and has not said they stopped stops showing
/// after this long.
pub const SHOWN_FOR_MS: u64 = 15_000;

/// A typing message arrived. Nothing is kept when the user has typing
/// indicators off here, or when the person is blocked or waiting for approval.
pub(crate) fn apply(db: &Db, sender: &ServiceId, message: &TypingMessage, now: u64) -> Result<()> {
    if !crate::settings::in_force(db)?.typing_indicators {
        return Ok(());
    }
    let chat = match message.group_id.as_deref() {
        Some(group) => match groups::chat_of_group_id(db, group)? {
            Some(chat) => chat,
            None => return Ok(()),
        },
        None => ChatId::Contact(*sender),
    };
    if crate::blocking::is_blocked(db, *sender, &chat)? || crate::chats::is_request(db, &chat)? {
        return Ok(());
    }
    let started = message.action.and_then(|a| Action::try_from(a).ok()) == Some(Action::Started);
    db.run(|c| {
        if started {
            c.execute(
                "INSERT INTO typing (chat_id, sender, at) VALUES (?1, ?2, ?3)
                 ON CONFLICT (chat_id, sender) DO UPDATE SET at = ?3",
                params![chat.to_text(), sender.service_id_string(), now as i64],
            )
        } else {
            c.execute(
                "DELETE FROM typing WHERE chat_id = ?1 AND sender = ?2",
                params![chat.to_text(), sender.service_id_string()],
            )
        }
    })?;
    Ok(())
}

/// What a person was typing has arrived.
pub(crate) fn stopped(db: &Db, chat: &ChatId, sender: &ServiceId) -> Result<()> {
    db.run(|c| {
        c.execute(
            "DELETE FROM typing WHERE chat_id = ?1 AND sender = ?2",
            params![chat.to_text(), sender.service_id_string()],
        )
    })?;
    Ok(())
}

/// Who is typing in a chat at `now`.
pub fn typing_in(db: &Db, chat: &ChatId, now: u64) -> Result<Vec<String>> {
    db.run(|c| {
        c.execute(
            "DELETE FROM typing WHERE at + ?1 <= ?2",
            params![SHOWN_FOR_MS as i64, now as i64],
        )
    })?;
    Ok(db.run(|c| {
        c.prepare("SELECT sender FROM typing WHERE chat_id = ?1 ORDER BY at")?
            .query_map([chat.to_text()], |row| row.get(0))?
            .collect()
    })?)
}
