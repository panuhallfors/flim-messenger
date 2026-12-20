// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

//! The user's own profile as Signal has it, to show in settings (decision
//! 019). It is edited in Signal, never here. The username is not here: Signal
//! keeps it only in the account's storage, which Flim does not read (032).

use futures::AsyncReadExt;
use libsignal_service::profile_cipher::ProfileCipher;
use serde::{Deserialize, Serialize};

use crate::{Error, Result, client::Client, db::Db};

const KEY: &str = "own_profile";
/// A picture larger than this is not taken.
const MOST_PICTURE: usize = 2 * 1024 * 1024;

#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct OwnProfile {
    /// The name, as Signal shows it. Empty if the account has none.
    pub name: String,
    /// A picture file (JPEG or PNG), if the account has one.
    pub picture: Option<Vec<u8>>,
}

/// What was fetched last, or nothing.
pub fn load(db: &Db) -> Result<OwnProfile> {
    Ok(db
        .get(KEY)?
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default())
}

/// Reads the profile again from Signal and keeps it.
pub async fn refresh(client: &mut Client) -> Result<OwnProfile> {
    let key = client.account.profile_key();
    let encrypted = client
        .identified_socket()
        .await?
        .retrieve_profile_by_id(client.account.aci(), Some(key))
        .await?;
    let profile = ProfileCipher::new(key)
        .decrypt(encrypted)
        .map_err(|_| Error::Invalid("profile"))?;
    let name = profile
        .name
        .map(|name| name.to_string())
        .unwrap_or_default();
    let picture = match profile.avatar.filter(|path| !path.is_empty()) {
        Some(path) => {
            let mut bytes = Vec::new();
            let mut stream = client
                .unidentified_socket()
                .await?
                .retrieve_profile_avatar(&path)
                .await?;
            (&mut stream)
                .take(MOST_PICTURE as u64 + 1)
                .read_to_end(&mut bytes)
                .await?;
            if bytes.len() > MOST_PICTURE {
                None
            } else {
                ProfileCipher::new(key).decrypt_avatar(&bytes).ok()
            }
        }
        None => None,
    };
    let own = OwnProfile { name, picture };
    client.db.set(
        KEY,
        &serde_json::to_vec(&own).map_err(|_| Error::Invalid("profile"))?,
    )?;
    Ok(own)
}

/// Keeps the profile key a person's message came with. The newest wins.
pub(crate) fn remember_key(db: &Db, person: &str, key: &[u8]) -> Result<()> {
    if key.len() != 32 {
        return Ok(());
    }
    db.run(|c| {
        c.execute(
            "INSERT OR REPLACE INTO profile_keys (service_id, key) VALUES (?1, ?2)",
            rusqlite::params![person, key],
        )
    })?;
    Ok(())
}

/// The profile key a person has sent, if any.
pub(crate) fn key_of(db: &Db, person: &str) -> Result<Option<[u8; 32]>> {
    use rusqlite::OptionalExtension;
    let key: Option<Vec<u8>> = db.run(|c| {
        c.query_row(
            "SELECT key FROM profile_keys WHERE service_id = ?1",
            [person],
            |row| row.get(0),
        )
        .optional()
    })?;
    Ok(key.and_then(|key| key.try_into().ok()))
}
