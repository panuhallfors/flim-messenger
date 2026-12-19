// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

//! Safety numbers and the verified mark (decision 015). The result of the
//! comparison is libsignal's; nothing here overrides or hides it.

use std::sync::Arc;

use libsignal_protocol::{Fingerprint, IdentityKey, IdentityKeyStore, ServiceId};
use rusqlite::{OptionalExtension, params};

use crate::{
    Error, Result,
    db::Db,
    messages::ChatId,
    protocol::{Identity, Store},
};

/// How a safety number is made: the same version and rounds as Signal's apps.
const VERSION: u32 = 2;
const ITERATIONS: u32 = 5200;

#[derive(Clone, PartialEq, Eq, uniffi::Record)]
pub struct SafetyNumber {
    /// Sixty digits, in twelve groups of five.
    pub digits: String,
    /// What the QR code holds.
    pub code: Vec<u8>,
}

/// The identity key Signal has told us for a person, if there has been a
/// conversation with them.
fn remote_key(db: &Db, person: &ServiceId) -> Result<Option<IdentityKey>> {
    let record: Option<Vec<u8>> = db.run(|c| {
        c.query_row(
            "SELECT record FROM identities WHERE identity = 'aci' AND address = ?1",
            [person.service_id_string()],
            |row| row.get(0),
        )
        .optional()
    })?;
    Ok(record
        .map(|record| IdentityKey::decode(&record))
        .transpose()?)
}

fn person(chat: &ChatId) -> Result<ServiceId> {
    match chat {
        ChatId::Contact(id) => Ok(*id),
        ChatId::Group(_) => Err(Error::Invalid("a group has no safety number")),
    }
}

fn fingerprint(db: &Arc<Db>, own: &ServiceId, chat: &ChatId) -> Result<Option<Fingerprint>> {
    let person = person(chat)?;
    let Some(remote) = remote_key(db, &person)? else {
        return Ok(None);
    };
    let local = *futures::executor::block_on(
        Store::new(db.clone(), Identity::Aci).get_identity_key_pair(),
    )?
    .identity_key();
    Fingerprint::new(
        VERSION,
        ITERATIONS,
        own.raw_uuid().as_bytes(),
        &local,
        person.raw_uuid().as_bytes(),
        &remote,
    )
    .map(Some)
    .map_err(|_| Error::Invalid("safety number"))
}

/// Sixty digits in twelve groups of five, as Signal shows them.
fn grouped(digits: &str) -> String {
    digits
        .as_bytes()
        .chunks(5)
        .map(|group| String::from_utf8_lossy(group).into_owned())
        .collect::<Vec<_>>()
        .join(" ")
}

/// The number to compare with the other person, or `None` before there is
/// anything to compare.
pub fn number(db: &Arc<Db>, own: &ServiceId, chat: &ChatId) -> Result<Option<SafetyNumber>> {
    let Some(fingerprint) = fingerprint(db, own, chat)? else {
        return Ok(None);
    };
    Ok(Some(SafetyNumber {
        digits: grouped(
            &fingerprint
                .display_string()
                .map_err(|_| Error::Invalid("safety number"))?,
        ),
        code: fingerprint
            .scannable
            .serialize()
            .map_err(|_| Error::Invalid("safety number"))?,
    }))
}

/// Compares with a code scanned from the other person's phone. A match marks
/// them as verified. A code that cannot be read is an error, not a mismatch.
pub fn compare(db: &Arc<Db>, own: &ServiceId, chat: &ChatId, scanned: &[u8]) -> Result<bool> {
    let Some(fingerprint) = fingerprint(db, own, chat)? else {
        return Err(Error::Invalid("nothing to compare yet"));
    };
    let same = fingerprint
        .scannable
        .compare(scanned)
        .map_err(|_| Error::Invalid("code"))?;
    if same {
        set_verified(db, chat, true)?;
    }
    Ok(same)
}

/// Marks the person's present key as verified, or clears the mark.
pub fn set_verified(db: &Db, chat: &ChatId, verified: bool) -> Result<()> {
    let person = person(chat)?;
    if !verified {
        db.run(|c| {
            c.execute(
                "DELETE FROM verified WHERE address = ?1",
                [person.service_id_string()],
            )
        })?;
        return Ok(());
    }
    let key = remote_key(db, &person)?.ok_or(Error::Invalid("nothing to verify yet"))?;
    db.run(|c| {
        c.execute(
            "INSERT INTO verified (address, record, changed) VALUES (?1, ?2, 0)
             ON CONFLICT (address) DO UPDATE SET record = ?2, changed = 0",
            params![person.service_id_string(), key.serialize().to_vec()],
        )
    })?;
    Ok(())
}

pub fn is_verified(db: &Db, chat: &ChatId) -> Result<bool> {
    let person = person(chat)?;
    Ok(db.run(|c| {
        c.query_row(
            "SELECT EXISTS (SELECT 1 FROM verified WHERE address = ?1 AND NOT changed)",
            [person.service_id_string()],
            |row| row.get(0),
        )
    })?)
}

/// A verified person's key changed and the user has not yet said it is fine:
/// the next message needs a confirmation.
pub fn needs_confirmation(db: &Db, chat: &ChatId) -> Result<bool> {
    let ChatId::Contact(person) = chat else {
        return Ok(false);
    };
    Ok(db.run(|c| {
        c.query_row(
            "SELECT EXISTS (SELECT 1 FROM verified WHERE address = ?1 AND changed)",
            [person.service_id_string()],
            |row| row.get(0),
        )
    })?)
}

/// The user accepts the new key: the old mark goes and sending is allowed.
pub fn confirm_change(db: &Db, chat: &ChatId) -> Result<()> {
    set_verified(db, chat, false)
}

/// Called when a person's key was replaced: the chat gets a line, and a
/// verified mark is withdrawn until the user confirms.
pub(crate) fn key_changed(db: &Db, address: &str) -> Result<()> {
    db.run(|c| {
        c.execute(
            "UPDATE verified SET changed = 1 WHERE address = ?1",
            [address],
        )
    })?;
    Ok(())
}
