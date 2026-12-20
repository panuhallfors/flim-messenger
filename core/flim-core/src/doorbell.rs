// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

//! The doorbell (decision 022). The recipient makes one random token for each
//! chat and gives its hash to the relay, and the token itself to the other
//! person as Flim data. After Signal has accepted a new message, the sender
//! sends the recipient's token to the relay, which wakes the recipient's phone.
//! The relay never sees who the user is, what was written or to whom.

use std::time::Duration;

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use rand::RngCore;
use rusqlite::{OptionalExtension, params};
use sha2::{Digest, Sha256};

use crate::{Error, Result, client::Client, db::Db, messages::ChatId};

pub(crate) const RELAY: &str = "doorbell:relay";
/// The credential of a registration that is to be removed from the relay.
pub(crate) const LEAVING: &str = "doorbell:leaving";
const CREDENTIAL: &str = "doorbell:credential";
const ADDRESS: &str = "doorbell:address";
const TIMEOUT: Duration = Duration::from_secs(8);

/// The token is on the relay as it is meant to be.
const IN_SYNC: i64 = 1;
/// To be added, or changed, at the relay.
const TO_SET: i64 = 0;
/// To be removed from the relay and then forgotten.
const TO_REMOVE: i64 = 2;
/// Muted for good: to be removed from the relay, and the row kept, so that
/// unmuting gives the same token again.
const TO_REMOVE_KEEP: i64 = 3;
/// Muted for good, and gone from the relay.
const MUTED: i64 = 4;

/// Which of Apple's two push services an address belongs to, or Google's.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum PushService {
    /// Builds run from Xcode.
    ApnsSandbox,
    /// All other iOS builds.
    Apns,
    Fcm,
}

impl PushService {
    fn name(self) -> &'static str {
        match self {
            Self::ApnsSandbox => "apns_sandbox",
            Self::Apns => "apns",
            Self::Fcm => "fcm",
        }
    }
}

fn http() -> Result<reqwest::Client> {
    // A plain client: no cookies, no user agent, nothing that says who asks.
    Ok(reqwest::Client::builder().timeout(TIMEOUT).build()?)
}

fn url(db: &Db, path: &str) -> Result<Option<String>> {
    Ok(db
        .get(RELAY)?
        .and_then(|bytes| String::from_utf8(bytes).ok())
        .map(|base| format!("{}{path}", base.trim_end_matches('/'))))
}

fn hash_of(token: &[u8]) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(token))
}

/// Says where the relay is. Done at each start, so that a changed address needs
/// no migration.
pub fn configure(db: &Db, relay_url: &str) -> Result<()> {
    Ok(db.set(RELAY, relay_url.as_bytes())?)
}

/// Whether this device has a place at the relay: only then does Flim give out
/// tokens, because otherwise they would ring nothing.
pub fn is_registered(db: &Db) -> Result<bool> {
    Ok(db.get(CREDENTIAL)?.is_some())
}

/// Registers the push address, or gives the relay the new one. After a new
/// registration, the tokens that exist are added again (decision 022).
pub async fn register(client: &mut Client, address: &str, service: PushService) -> Result<()> {
    let db = &client.db;
    finish_leaving(db).await?;
    let http = http()?;
    let body = serde_json::json!({"push_address": address, "service": service.name()});
    if let Some(credential) = db.get(CREDENTIAL)? {
        let credential = String::from_utf8_lossy(&credential).into_owned();
        let Some(path) = url(db, "/v1/registrations/address")? else {
            return Err(Error::Invalid("no relay"));
        };
        let response = http
            .put(path)
            .bearer_auth(&credential)
            .json(&body)
            .send()
            .await?;
        if response.status().is_success() {
            db.set(ADDRESS, address.as_bytes())?;
            return sync(client).await;
        }
        if response.status().as_u16() != 401 {
            return Err(Error::Invalid("relay refused"));
        }
        // The relay no longer knows us, for example after its database was lost.
    }
    let Some(path) = url(db, "/v1/registrations")? else {
        return Err(Error::Invalid("no relay"));
    };
    let response = http
        .post(path)
        .json(&body)
        .send()
        .await?
        .error_for_status()?;
    let reply: serde_json::Value = response.json().await?;
    let credential = reply["credential"]
        .as_str()
        .ok_or(Error::Invalid("relay reply"))?;
    db.set(CREDENTIAL, credential.as_bytes())?;
    db.set(ADDRESS, address.as_bytes())?;
    db.run(|c| {
        c.execute(
            "UPDATE doorbell_tokens SET state = ?1 WHERE state = ?2",
            params![TO_SET, IN_SYNC],
        )
    })?;
    sync(client).await
}

/// Takes the registration away from the relay, on unlinking here or from
/// elsewhere (decision 009). If the relay cannot be reached, the credential is
/// kept for [`finish_leaving`]. The tokens stay, for linking again.
pub async fn unregister(db: &Db) -> Result<()> {
    db.atomically(|c| {
        c.execute(
            "INSERT OR REPLACE INTO kv (key, value) SELECT ?1, value FROM kv WHERE key = ?2",
            [LEAVING, CREDENTIAL],
        )?;
        c.execute("DELETE FROM kv WHERE key = ?1", [CREDENTIAL])
    })?;
    finish_leaving(db).await
}

/// Removes a registration that could not be removed when the device was
/// unlinked, if there is one.
pub async fn finish_leaving(db: &Db) -> Result<()> {
    let (Some(credential), Some(path)) = (db.get(LEAVING)?, url(db, "/v1/registrations")?) else {
        return Ok(());
    };
    let credential = String::from_utf8_lossy(&credential).into_owned();
    let Ok(response) = http()?.delete(path).bearer_auth(credential).send().await else {
        return Ok(());
    };
    // 401: the relay does not know it any more.
    if response.status().is_success() || response.status().as_u16() == 401 {
        db.run(|c| c.execute("DELETE FROM kv WHERE key = ?1", [LEAVING]))?;
    }
    Ok(())
}

/// What the token for a chat is, made if there is none yet. Only if the device
/// is registered and the chat has been accepted. It follows how the chat is muted.
pub(crate) fn token_for_sending(db: &Db, chat: &ChatId) -> Result<Option<Vec<u8>>> {
    if !is_registered(db)? || crate::chats::is_request(db, chat)? {
        return Ok(None);
    }
    let existing: Option<(Vec<u8>, i64)> = db.run(|c| {
        c.query_row(
            "SELECT token, state FROM doorbell_tokens WHERE chat_id = ?1",
            [chat.to_text()],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()
    })?;
    match existing {
        Some((_, TO_REMOVE)) => Ok(None),
        Some((token, _)) => Ok(Some(token)),
        None => {
            let mut token = vec![0_u8; 32];
            rand::rng().fill_bytes(&mut token);
            // A chat muted for good has its token, but not at the relay.
            db.run(|c| {
                c.execute(
                    "INSERT INTO doorbell_tokens (chat_id, token, state, start_at)
                     SELECT ?1, ?2, CASE WHEN until = ?5 THEN ?4 ELSE ?3 END,
                            CASE WHEN until = ?5 THEN 0 ELSE until END
                     FROM (SELECT COALESCE(MAX(muted_until), 0) AS until FROM chats WHERE id = ?1)",
                    params![chat.to_text(), token, TO_SET, MUTED, i64::MAX],
                )
            })?;
            Ok(Some(token))
        }
    }
}

/// Mutes a chat until a time (milliseconds), forever, or not at all. The token
/// stays at the relay with a start time, so it works again by itself. Muting
/// without end removes it, and unmuting gives the same token back.
pub fn set_muted(db: &Db, chat: &ChatId, until: Option<u64>) -> Result<()> {
    db.run(|c| {
        c.execute(
            "INSERT INTO chats (id) VALUES (?1) ON CONFLICT (id) DO NOTHING",
            [chat.to_text()],
        )?;
        c.execute(
            "UPDATE chats SET muted_until = ?2 WHERE id = ?1",
            params![chat.to_text(), until.unwrap_or(0).min(i64::MAX as u64) as i64],
        )?;
        let (state, start) = match until {
            None => (TO_SET, 0),
            Some(u64::MAX) => (TO_REMOVE_KEEP, 0),
            Some(until) => (TO_SET, until as i64),
        };
        c.execute(
            "UPDATE doorbell_tokens SET state = ?2, start_at = ?3 WHERE chat_id = ?1 AND state != 2",
            params![chat.to_text(), state, start],
        )
    })?;
    Ok(())
}

/// Blocking, leaving a group or declining a request: the token is removed at
/// the relay and thrown away.
pub fn forget(db: &Db, chat: &ChatId) -> Result<()> {
    db.run(|c| {
        c.execute(
            "UPDATE doorbell_tokens SET state = ?2 WHERE chat_id = ?1",
            params![chat.to_text(), TO_REMOVE],
        )?;
        c.execute(
            "DELETE FROM peer_tokens WHERE chat_id = ?1",
            [chat.to_text()],
        )
    })?;
    Ok(())
}

/// Brings the relay in line with the tokens here. Tries each once, and what
/// does not work is left for next time.
pub async fn sync(client: &mut Client) -> Result<()> {
    let db = &client.db;
    let (Some(credential), Some(base)) = (db.get(CREDENTIAL)?, url(db, "/v1/tokens")?) else {
        return Ok(());
    };
    let credential = String::from_utf8_lossy(&credential).into_owned();
    let http = http()?;
    let rows: Vec<(String, Vec<u8>, i64, i64)> = db.run(|c| {
        c.prepare("SELECT chat_id, token, state, start_at FROM doorbell_tokens WHERE state IN (0, 2, 3) AND ?1")?
            .query_map([true], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)))?
            .collect()
    })?;
    for (chat, token, state, start_at) in rows {
        let address = format!("{base}/{}", hash_of(&token));
        let result = match state {
            TO_SET => {
                http.put(&address)
                    .bearer_auth(&credential)
                    .json(&serde_json::json!({ "start_at": start_at }))
                    .send()
                    .await
            }
            _ => http.delete(&address).bearer_auth(&credential).send().await,
        };
        let Ok(response) = result else { break };
        if response.status().as_u16() == 401 {
            // Not known any more: registering again adds everything again.
            db.run(|c| c.execute("DELETE FROM kv WHERE key = ?1", [CREDENTIAL]))?;
            break;
        }
        if !response.status().is_success() {
            continue;
        }
        // Only if it is still what the relay was told: the user may have muted
        // or blocked the chat meanwhile.
        db.run(|c| {
            if state == TO_REMOVE {
                return c.execute(
                    "DELETE FROM doorbell_tokens WHERE chat_id = ?1 AND state = ?2",
                    params![chat, TO_REMOVE],
                );
            }
            c.execute(
                "UPDATE doorbell_tokens SET state = ?2
                 WHERE chat_id = ?1 AND state = ?3 AND start_at = ?4",
                params![
                    chat,
                    if state == TO_SET { IN_SYNC } else { MUTED },
                    state,
                    start_at
                ],
            )
        })?;
    }
    Ok(())
}

/// A token someone gave us for a chat (decision 021).
pub(crate) fn remember(db: &Db, chat: &ChatId, person: &str, token: &[u8]) -> Result<()> {
    if token.len() < 16 || token.len() > 64 {
        return Ok(());
    }
    db.run(|c| {
        c.execute(
            "INSERT INTO peer_tokens (chat_id, person, token) VALUES (?1, ?2, ?3)
             ON CONFLICT (chat_id, person) DO UPDATE SET token = ?3",
            params![chat.to_text(), person, token],
        )
    })?;
    Ok(())
}

/// Rings for a new message that Signal has accepted: once for each person in
/// the chat whose token is known. Nothing but the token is sent. A ring that
/// does not get through is not repeated: the message is there at the next fetch.
pub async fn ring(db: &Db, chat: &ChatId) -> Result<()> {
    let Some(path) = url(db, "/v1/ring")? else {
        return Ok(());
    };
    let tokens: Vec<Vec<u8>> = db.run(|c| {
        c.prepare("SELECT token FROM peer_tokens WHERE chat_id = ?1")?
            .query_map([chat.to_text()], |row| row.get(0))?
            .collect()
    })?;
    let http = http()?;
    // In a group the members share one token, and it is rung once for each, as
    // the relay cannot tell which of them was rung.
    for token in tokens {
        let rung = http
            .post(&path)
            .json(&serde_json::json!({ "token": URL_SAFE_NO_PAD.encode(token) }))
            .send()
            .await;
        // The relay cannot be reached, so the others would only wait for it too.
        if rung.is_err() {
            break;
        }
    }
    Ok(())
}

/// Throws away the tokens of the chats that are on the block list now.
pub(crate) fn forget_blocked(db: &Db) -> Result<()> {
    let chats: Vec<String> = db.run(|c| {
        c.prepare("SELECT chat_id FROM doorbell_tokens UNION SELECT chat_id FROM peer_tokens")?
            .query_map([], |row| row.get(0))?
            .collect()
    })?;
    for chat in chats {
        let chat = ChatId::parse(&chat)?;
        if crate::blocking::is_chat_blocked(db, &chat)? {
            forget(db, &chat)?;
        }
    }
    Ok(())
}

/// For the tests: how many tokens are waiting for the relay.
pub fn waiting(db: &Db) -> Result<u32> {
    Ok(db.run(|c| {
        c.query_row(
            "SELECT COUNT(*) FROM doorbell_tokens WHERE state IN (0, 2, 3) AND ?1",
            [true],
            |row| row.get(0),
        )
    })?)
}

pub fn has_token_for(db: &Db, chat: &ChatId, person: &str) -> Result<bool> {
    Ok(db.run(|c| {
        c.query_row(
            "SELECT COUNT(*) FROM peer_tokens WHERE chat_id = ?1 AND person = ?2",
            params![chat.to_text(), person],
            |row| row.get::<_, i64>(0),
        )
    })? > 0)
}
