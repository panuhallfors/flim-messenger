// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

//! Starting a chat with someone by their username or phone number, through
//! Signal's own private lookup (decision 010).
//!
//! A phone number is looked up in Signal's enclave, which for a stranger gives
//! only the identifier of the number (a PNI). When they answer, their message
//! proves which account that is, and the two chats become one ([`merge`]).

use std::time::Duration;

use libsignal_protocol::ServiceId;
use libsignal_service::{
    messagepipe::WebSocketRequestMessage,
    websocket::{SignalWebSocket, Unidentified},
};
use reqwest::Method;
use rusqlite::{OptionalExtension, params};
use uuid::Uuid;

use crate::{Error, Result, chats, client::Client, db::Db, messages::ChatId};

/// How long a lookup may take.
const PATIENCE: Duration = Duration::from_secs(30);

/// The number as Signal writes it, from what was typed. It must have the
/// country code.
fn phone_number(typed: &str) -> Result<String> {
    // "+358 (0)40": the zero is for calls inside the country.
    let bare: String = typed
        .replace("(0)", "")
        .chars()
        .filter(|c| !c.is_whitespace() && !"-().".contains(*c))
        .collect();
    let digits = bare
        .strip_prefix('+')
        .or_else(|| bare.strip_prefix("00"))
        .filter(|digits| {
            (7..=15).contains(&digits.len())
                && digits.bytes().all(|b| b.is_ascii_digit())
                && !digits.starts_with('0')
        })
        .ok_or(Error::Invalid("phone number"))?;
    Ok(format!("+{digits}"))
}

/// Keeps what is known of someone who was looked up, and opens their chat.
fn found(db: &Db, id: ServiceId, name: Option<&str>, number: Option<&str>) -> Result<String> {
    let id = account_of(db, &id)?;
    db.run(|c| {
        c.execute(
            "INSERT INTO found_people (id, name, number) VALUES (?1, ?2, ?3)
             ON CONFLICT (id) DO UPDATE SET name = COALESCE(?2, name),
                 number = COALESCE(?3, number)",
            params![id.service_id_string(), name, number],
        )
    })?;
    let chat = ChatId::Contact(id);
    // The user chose to write to them, so this is not a message request.
    chats::accepted(db, &chat)?;
    Ok(chat.to_text())
}

/// The chat with a phone number that the account's storage already names.
fn known_number(db: &Db, number: &str) -> Result<Option<String>> {
    Ok(db.run(|c| {
        c.query_row(
            "SELECT id FROM contacts WHERE number = ?1 ORDER BY id LIKE 'PNI:%'",
            [number],
            |row| row.get::<_, String>(0),
        )
        .optional()
    })?)
}

/// The chat with whoever has this phone number, or `None` if nobody on Signal
/// lets it be found.
pub async fn by_phone_number(client: &mut Client, typed: &str) -> Result<Option<String>> {
    let number = phone_number(typed)?;
    let db = client.db.clone();
    if number == client.account.phone_number {
        return Ok(Some(ChatId::Contact(client.own_service_id()).to_text()));
    }
    if let Some(id) = known_number(&db, &number)? {
        let id = ServiceId::parse_from_service_id_string(&id).ok_or(Error::UnknownChat)?;
        return found(&db, id, None, Some(&number)).map(Some);
    }
    let mut socket = client.identified_socket().await?;
    let id = tokio::time::timeout(
        PATIENCE,
        socket.discover_contact_by_phone_number(number.as_str()),
    )
    .await
    .map_err(|_| Error::NoAnswer)??;
    id.map(|id| found(&db, id, None, Some(&number))).transpose()
}

/// The chat with whoever has this username, or `None` if nobody has it.
pub async fn by_username(client: &mut Client, typed: &str) -> Result<Option<String>> {
    let typed = typed.trim().trim_start_matches('@');
    let username = usernames::Username::new(typed).map_err(|_| Error::Invalid("username"))?;
    let db = client.db.clone();
    let socket = client.unidentified_socket().await?;
    let Some(id) = look_up(socket, &username.hash()).await? else {
        return Ok(None);
    };
    found(&db, id, Some(typed), None).map(Some)
}

async fn look_up(
    mut socket: SignalWebSocket<Unidentified>,
    hash: &[u8],
) -> Result<Option<ServiceId>> {
    use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};

    #[derive(serde::Deserialize)]
    struct Found {
        uuid: Uuid,
    }

    let request = WebSocketRequestMessage::new(Method::GET)
        .path(format!(
            "/v1/accounts/username_hash/{}",
            URL_SAFE_NO_PAD.encode(hash)
        ))
        .build();
    let response = tokio::time::timeout(PATIENCE, socket.request(request))
        .await
        .map_err(|_| Error::NoAnswer)??;
    match response.status() {
        200 => {
            let found: Found =
                serde_json::from_slice(response.body()).map_err(|_| Error::Invalid("answer"))?;
            Ok(Some(libsignal_core::Aci::from(found.uuid).into()))
        }
        404 => Ok(None),
        _ => Err(Error::NoAnswer),
    }
}

/// The name and number of someone who was looked up.
pub(crate) fn get(db: &Db, id: &str) -> Result<Option<(Option<String>, Option<String>)>> {
    Ok(db.run(|c| {
        c.query_row(
            "SELECT name, number FROM found_people WHERE id = ?1",
            [id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()
    })?)
}

/// The account that a phone number's identifier is known to be, or else `id`.
fn account_of(db: &Db, id: &ServiceId) -> Result<ServiceId> {
    let account: Option<String> = db.run(|c| {
        c.query_row(
            "SELECT account FROM number_ids WHERE number_id = ?1",
            [id.service_id_string()],
            |row| row.get(0),
        )
        .optional()
    })?;
    Ok(account
        .and_then(|account| ServiceId::parse_from_service_id_string(&account))
        .unwrap_or(*id))
}

/// The chat that `chat` is now: another one after [`merge`].
pub fn current_chat(db: &Db, chat: &ChatId) -> Result<ChatId> {
    Ok(match chat {
        ChatId::Contact(id) => ChatId::Contact(account_of(db, id)?),
        ChatId::Group(_) => chat.clone(),
    })
}

/// Remembers which account a phone number's identifier is, and makes the chat
/// with the number, if there is one, part of the chat with the account.
pub(crate) fn merge(db: &Db, number_id: &ServiceId, account: &ServiceId) -> Result<()> {
    if number_id == account {
        return Ok(());
    }
    let old = ChatId::Contact(*number_id);
    let from = old.to_text();
    let to = ChatId::Contact(*account).to_text();
    let exists: bool = db.run(|c| {
        c.execute(
            "INSERT OR REPLACE INTO number_ids (number_id, account) VALUES (?1, ?2)",
            [number_id.service_id_string(), account.service_id_string()],
        )?;
        c.query_row(
            "SELECT EXISTS (SELECT 1 FROM chats WHERE id = ?1)",
            [&from],
            |row| row.get(0),
        )
    })?;
    if !exists {
        return Ok(());
    }
    // The other person gets a new token, for the chat it is now.
    crate::doorbell::forget(db, &old)?;
    db.atomically(|c| {
        // Becomes the account's chat as it is, or gives way to the one there.
        c.execute(
            "UPDATE chats SET accepted = 1
             WHERE id = ?2 AND (SELECT accepted FROM chats WHERE id = ?1)",
            [&from, &to],
        )?;
        c.execute(
            "UPDATE OR IGNORE chats SET id = ?2 WHERE id = ?1",
            [&from, &to],
        )?;
        c.execute("DELETE FROM chats WHERE id = ?1", [&from])?;
        for table in [
            "messages",
            "reactions",
            "waiting_changes",
            "unsent_reads",
            "unsent_deletes",
            "drafts",
            "briefs",
            "notices",
        ] {
            c.execute(
                &format!("UPDATE OR IGNORE {table} SET chat_id = ?2 WHERE chat_id = ?1"),
                [&from, &to],
            )?;
            c.execute(&format!("DELETE FROM {table} WHERE chat_id = ?1"), [&from])?;
        }
        c.execute(
            "INSERT OR IGNORE INTO found_people (id, name, number)
             SELECT ?2, name, number FROM found_people WHERE id = ?1",
            [number_id.service_id_string(), account.service_id_string()],
        )?;
        Ok(())
    })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn d010_a_phone_number_is_read_with_its_country_code_however_it_is_spaced() {
        assert_eq!(phone_number("+358 40 123-4567").unwrap(), "+358401234567");
        assert_eq!(phone_number("00358 (40) 1234567").unwrap(), "+358401234567");
        assert_eq!(phone_number("+358 (0)40 1234567").unwrap(), "+358401234567");
        for wrong in ["040 1234567", "+0401234567", "+358 40 abc", "+1", ""] {
            assert!(phone_number(wrong).is_err(), "{wrong}");
        }
    }
}
