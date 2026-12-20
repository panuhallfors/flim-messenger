// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

//! Accepting and blocking, which belong to the Signal account and are synced to
//! its other devices (decision 015).

use libsignal_protocol::ServiceId;
use libsignal_service::{
    content::{SyncMessage, sync_message},
    proto::sync_message::{message_request_response, request},
    sender::ThreadIdentifier,
};
use rusqlite::params;

use crate::{Error, Result, client::Client, db::Db, groups::group_id, messages::ChatId};

const SYNCED: &str = "blocked_list_received";

/// How a chat is named in the block list.
fn entry(chat: &ChatId) -> (&'static str, String) {
    match chat {
        ChatId::Contact(id) => ("aci", id.service_id_string()),
        ChatId::Group(key) => ("group", hex::encode(group_id(key))),
    }
}

fn contains(db: &Db, chat: &ChatId) -> Result<bool> {
    let (kind, value) = entry(chat);
    Ok(db.run(|c| {
        c.query_row(
            "SELECT EXISTS (SELECT 1 FROM blocked WHERE kind = ?1 AND value = ?2)",
            params![kind, value],
            |row| row.get(0),
        )
    })?)
}

/// Whether a chat itself is on the list.
pub(crate) fn is_chat_blocked(db: &Db, chat: &ChatId) -> Result<bool> {
    contains(db, chat)
}

/// Whether a message is dropped: a blocked sender, or a blocked group.
pub fn is_blocked(db: &Db, sender: ServiceId, chat: &ChatId) -> Result<bool> {
    Ok(contains(db, &ChatId::Contact(sender))? || contains(db, chat)?)
}

/// Takes over the list the main device sent.
pub(crate) fn replace(db: &Db, blocked: &sync_message::Blocked) -> Result<()> {
    let ids = blocked
        .acis_binary
        .iter()
        .filter_map(|b| uuid::Uuid::from_slice(b).ok())
        .map(|uuid| uuid.to_string())
        .chain(blocked.acis.iter().cloned());
    let groups = blocked.group_ids.iter().map(hex::encode);
    let rows: Vec<(&str, String)> = ids
        .map(|id| ("aci", id))
        .chain(groups.map(|id| ("group", id)))
        .chain(blocked.numbers.iter().map(|n| ("number", n.clone())))
        .collect();
    db.atomically(|c| {
        c.execute("DELETE FROM blocked", [])?;
        for (kind, value) in &rows {
            c.execute(
                "INSERT OR IGNORE INTO blocked (kind, value) VALUES (?1, ?2)",
                params![kind, value],
            )?;
        }
        Ok(())
    })?;
    db.set(SYNCED, &[1])?;
    crate::doorbell::forget_blocked(db)
}

/// The whole list, as Signal's sync message carries it.
fn list(db: &Db) -> Result<sync_message::Blocked> {
    let rows: Vec<(String, String)> = db.run(|c| {
        c.prepare("SELECT kind, value FROM blocked ORDER BY kind, value")?
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
            .collect()
    })?;
    let mut list = sync_message::Blocked::default();
    for (kind, value) in rows {
        match kind.as_str() {
            "aci" => {
                if let Some(id) = ServiceId::parse_from_service_id_string(&value) {
                    list.acis_binary.push(id.raw_uuid().into_bytes().to_vec());
                }
                list.acis.push(value);
            }
            "group" => list
                .group_ids
                .push(hex::decode(value).map_err(|_| Error::Invalid("group id"))?),
            _ => list.numbers.push(value),
        }
    }
    Ok(list)
}

/// Asks the main device for the block list. It arrives with the next fetch.
pub async fn request_list(client: &mut Client) -> Result<()> {
    let own = client.own_service_id();
    client
        .sender()
        .await?
        .send_sync_message_request(&own, request::Type::Blocked)
        .await?;
    Ok(())
}

async fn respond(
    client: &mut Client,
    chat: &ChatId,
    action: message_request_response::Type,
) -> Result<()> {
    let thread = match chat {
        ChatId::Contact(id) => ThreadIdentifier::Aci(id.raw_uuid()),
        ChatId::Group(key) => ThreadIdentifier::Group(group_id(key)),
    };
    let own = client.own_service_id();
    client
        .sender()
        .await?
        .send_message_request_response(&own, &thread, action)
        .await?;
    Ok(())
}

/// Accepts a message request.
pub async fn accept(client: &mut Client, chat: &ChatId) -> Result<()> {
    respond(client, chat, message_request_response::Type::Accept).await?;
    crate::chats::accepted(&client.db, chat)
}

/// Deletes a message request, and the chat with it, on all devices.
pub async fn delete_request(client: &mut Client, chat: &ChatId) -> Result<()> {
    respond(client, chat, message_request_response::Type::Delete).await?;
    crate::chats::delete(&client.db, chat)
}

/// Blocks with the answer to a message request.
pub async fn block(client: &mut Client, chat: &ChatId) -> Result<()> {
    respond(client, chat, message_request_response::Type::Block).await?;
    add_locally(&client.db, chat)
}

/// Adds to the list here only: the user's other devices have told us.
pub(crate) fn add_locally(db: &Db, chat: &ChatId) -> Result<()> {
    // Their token goes: nobody blocked is rung for (decision 022).
    crate::doorbell::forget(db, chat)?;
    let (kind, value) = entry(chat);
    db.run(|c| {
        c.execute(
            "INSERT OR IGNORE INTO blocked (kind, value) VALUES (?1, ?2)",
            params![kind, value],
        )
    })?;
    Ok(())
}

/// Adds or removes someone and sends the whole list. Refused until the main
/// device's list has arrived, because sending replaces it.
pub async fn set_in_list(client: &mut Client, chat: &ChatId, blocked: bool) -> Result<()> {
    if client.db.get(SYNCED)?.is_none() {
        return Err(Error::BlockedListUnknown);
    }
    let (kind, value) = entry(chat);
    if blocked {
        crate::doorbell::forget(&client.db, chat)?;
    }
    client.db.run(|c| {
        let statement = if blocked {
            "INSERT OR IGNORE INTO blocked (kind, value) VALUES (?1, ?2)"
        } else {
            "DELETE FROM blocked WHERE kind = ?1 AND value = ?2"
        };
        c.execute(statement, params![kind, value])
    })?;
    let list = list(&client.db)?;
    client
        .sender()
        .await?
        .send_sync_message(SyncMessage {
            content: Some(sync_message::Content::Blocked(list)),
            ..SyncMessage::with_padding(&mut rand::rng())
        })
        .await?;
    Ok(())
}

/// The groups the phone knows, as the block list names them mapped to their chat.
pub fn known_groups(db: &Db) -> Result<std::collections::HashMap<String, String>> {
    let chats: Vec<String> = db.run(|c| {
        c.prepare("SELECT id FROM chats WHERE id LIKE 'g:%'")?
            .query_map([], |row| row.get(0))?
            .collect()
    })?;
    Ok(chats
        .into_iter()
        .filter_map(|text| match ChatId::parse(&text) {
            Ok(chat @ ChatId::Group(_)) => Some((entry(&chat).1, text)),
            _ => None,
        })
        .collect())
}

/// The block list as kind and value pairs.
pub fn entries(db: &Db) -> Result<Vec<(String, String)>> {
    Ok(db.run(|c| {
        c.prepare("SELECT kind, value FROM blocked ORDER BY kind, value")?
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
            .collect()
    })?)
}
