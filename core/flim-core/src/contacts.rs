// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

//! The user's contacts, as the main device sends them, and the names shown
//! for people (decision 010).

use libsignal_protocol::ServiceId;
use libsignal_service::proto::{AttachmentPointer, ContactDetails, sync_message::request};
use prost::Message;
use rusqlite::{OptionalExtension, params};

use crate::{Result, attachments, client::Client, db::Db, messages::ChatId};

#[derive(Clone, PartialEq, Eq, uniffi::Record)]
pub struct Contact {
    /// Account identifier: the chat is `c:` and this.
    pub id: String,
    /// The name in the user's address book, if the main device sent one.
    pub name: Option<String>,
    pub number: Option<String>,
}

/// Reads the contacts file after it was decrypted: records one after another,
/// each followed by its picture, which is not kept.
pub fn parse(mut bytes: &[u8]) -> Result<Vec<Contact>> {
    let mut found = Vec::new();
    while !bytes.is_empty() {
        let details = ContactDetails::decode_length_delimited(&mut bytes)
            .map_err(|_| crate::Error::Invalid("contacts"))?;
        if let Some(length) = details.avatar.as_ref().and_then(|avatar| avatar.length) {
            let length = length as usize;
            if length > bytes.len() {
                return Err(crate::Error::Invalid("contacts"));
            }
            bytes = &bytes[length..];
        }
        let id = details
            .aci
            .as_deref()
            .and_then(ServiceId::parse_from_service_id_string)
            .map(|id| id.service_id_string())
            .or_else(|| {
                details
                    .aci_binary
                    .as_deref()
                    .and_then(|bytes| uuid::Uuid::from_slice(bytes).ok())
                    .map(|uuid| uuid.to_string())
            });
        let Some(id) = id else { continue };
        found.push(Contact {
            id,
            name: details.name.filter(|name| !name.is_empty()),
            number: details.number.filter(|number| !number.is_empty()),
        });
    }
    Ok(found)
}

/// Replaces the contacts with a new full list.
pub fn replace(db: &Db, contacts: &[Contact]) -> Result<()> {
    db.atomically(|c| {
        c.execute("DELETE FROM contacts", [])?;
        for contact in contacts {
            c.execute(
                "INSERT OR REPLACE INTO contacts (id, name, number) VALUES (?1, ?2, ?3)",
                params![contact.id, contact.name, contact.number],
            )?;
        }
        Ok(())
    })?;
    Ok(())
}

pub fn get(db: &Db, id: &str) -> Result<Option<Contact>> {
    Ok(db.run(|c| {
        c.query_row(
            "SELECT id, name, number FROM contacts WHERE id = ?1",
            [id],
            |row| {
                Ok(Contact {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    number: row.get(2)?,
                })
            },
        )
        .optional()
    })?)
}

/// Everyone, from A to Z; those without a name by their number.
pub fn list(db: &Db) -> Result<Vec<Contact>> {
    Ok(db.run(|c| {
        c.prepare(
            "SELECT id, name, number FROM contacts
             ORDER BY COALESCE(name, number, id) COLLATE NOCASE",
        )?
        .query_map([], |row| {
            Ok(Contact {
                id: row.get(0)?,
                name: row.get(1)?,
                number: row.get(2)?,
            })
        })?
        .collect()
    })?)
}

/// Keeps the pointer to the contacts file that the main device sent. It is
/// fetched after the message is stored, not inside the transaction.
pub(crate) fn note_file(db: &Db, pointer: &AttachmentPointer) -> Result<()> {
    db.set("contacts_file", &pointer.encode_to_vec())?;
    Ok(())
}

/// Fetches the contacts file that is waiting, if one is.
pub async fn import_waiting(client: &mut Client) -> Result<bool> {
    let Some(bytes) = client.db.get("contacts_file")? else {
        return Ok(false);
    };
    let pointer = AttachmentPointer::decode(bytes.as_slice())
        .map_err(|_| crate::Error::Invalid("contacts"))?;
    let read = match attachments::download(client, &pointer).await {
        Ok(file) => parse(&file),
        Err(error) if attachments::is_final(&error) => Err(error),
        Err(error) => return Err(error),
    };
    let result = read.and_then(|contacts| replace(&client.db, &contacts));
    // Also when it could not be read: it would not read better the next time.
    client
        .db
        .run(|c| c.execute("DELETE FROM kv WHERE key = 'contacts_file'", []))?;
    result.map(|_| true)
}

/// Asks the main device for the contacts. They arrive with a later fetch.
pub async fn request(client: &mut Client) -> Result<()> {
    let own = client.own_service_id();
    client
        .sender()
        .await?
        .send_sync_message_request(&own, request::Type::Contacts)
        .await?;
    Ok(())
}

/// How a chat is titled, first match winning: the name in the address book,
/// then the number. The user's own chat is Note to Self in the app, and a
/// group has its own name. The nickname and the profile name come with
/// decision 032 and the profile fetch.
#[derive(Clone, PartialEq, Eq, uniffi::Record)]
pub struct Title {
    pub name: Option<String>,
    pub number: Option<String>,
}

pub fn title(db: &Db, chat: &ChatId) -> Result<Title> {
    match chat {
        ChatId::Contact(id) => Ok(get(db, &id.service_id_string())?.map_or(
            Title {
                name: None,
                number: None,
            },
            |contact| Title {
                name: contact.name,
                number: contact.number,
            },
        )),
        ChatId::Group(_) => Ok(Title {
            name: crate::group_state::load(db, chat)?.map(|group| group.title),
            number: None,
        }),
    }
}

/// Asks the main device for the account's settings (receipts, typing
/// indicators, link previews). They arrive with a later fetch.
pub async fn request_configuration(client: &mut Client) -> Result<()> {
    let own = client.own_service_id();
    client
        .sender()
        .await?
        .send_sync_message_request(&own, request::Type::Configuration)
        .await?;
    Ok(())
}
