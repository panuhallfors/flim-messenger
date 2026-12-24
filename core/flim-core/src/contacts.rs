// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

//! The user's contacts, as the account's storage has them (`storage`), and
//! the names shown for people (decision 010).

use libsignal_service::proto::sync_message::request;
use rusqlite::OptionalExtension;

use crate::{Result, client::Client, db::Db, messages::ChatId};

#[derive(Clone, PartialEq, Eq, uniffi::Record)]
pub struct Contact {
    /// Account identifier: the chat is `c:` and this.
    pub id: String,
    /// The name in the user's address book, if the main device sent one.
    pub name: Option<String>,
    pub number: Option<String>,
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

/// Those to start a chat with, from A to Z; those without a name by their number.
pub fn list(db: &Db) -> Result<Vec<Contact>> {
    Ok(db.run(|c| {
        c.prepare(
            "SELECT id, name, number FROM contacts WHERE listed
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

/// How a chat is titled, first match winning: the name in the address book,
/// then the number. The user's own chat is Note to Self in the app, and a
/// group has its own name.
#[derive(Clone, PartialEq, Eq, uniffi::Record)]
pub struct Title {
    pub name: Option<String>,
    pub number: Option<String>,
}

pub fn title(db: &Db, chat: &ChatId) -> Result<Title> {
    match chat {
        ChatId::Contact(id) => {
            let id = id.service_id_string();
            let contact = get(db, &id)?;
            // The storage may name someone who was looked up without saying more.
            let (name, number) = match contact.map(|contact| (contact.name, contact.number)) {
                Some((None, None)) | None => crate::find::get(db, &id)?.unwrap_or_default(),
                Some(known) => known,
            };
            Ok(Title { name, number })
        }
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
