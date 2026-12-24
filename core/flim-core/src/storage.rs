// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

//! The account's storage at Signal: contacts, groups and what the user has
//! set for each chat (decision 008). Flim reads it and never writes it.
//!
//! Every record is kept as it was read, so that only new ones are fetched, and
//! what the phone shows is made again from all of them.

use std::collections::HashSet;

use libsignal_account_keys::AccountEntropyPool;
use libsignal_core::Pni;
use libsignal_protocol::ServiceId;
use libsignal_service::{
    StorageService, StorageServiceError,
    master_key::{MasterKey, StorageServiceKey},
    proto::{
        AccountRecord, ContactRecord, GroupV2Record, StorageRecord,
        account_record::pinned_conversation::Identifier as Pinned,
        manifest_record::identifier::Type, storage_record::Record, sync_message::request,
    },
    push_service::ServiceError,
};
use prost::Message;
use rusqlite::{Connection, params};
use uuid::Uuid;

use crate::{Result, client::Client, db::Db, messages, messages::ChatId};

/// Set while there is something to read.
const DUE: &str = "storage_due";
/// The version of the storage that the kept records are of.
const VERSION: &str = "storage_version";
/// Set from linking until the first read and its groups are done: when the
/// last step was made, in milliseconds.
const PENDING: &str = "sync_pending";
const KEYS_ASKED: &str = "storage_keys_asked";
pub(crate) const ENTROPY_POOL: &str = "account_entropy_pool";

/// How long without progress before the first sync counts as slow.
const SLOW_AFTER: u64 = 30_000;
/// How many records are asked for at once.
const AT_ONCE: usize = 500;

/// Where the first sync after linking is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum SyncState {
    Done,
    Pending,
    /// Nothing has happened for a while.
    Slow,
}

/// Marks everything to be read from the start, after linking.
pub(crate) fn start(db: &Db, now: u64) -> Result<()> {
    db.run(|c| {
        c.execute("DELETE FROM storage_records", [])?;
        c.execute(
            "DELETE FROM kv WHERE key IN (?1, ?2)",
            [VERSION, KEYS_ASKED],
        )
    })?;
    db.set(PENDING, now.to_string().as_bytes())?;
    due(db)
}

/// The main device says the storage changed.
pub(crate) fn due(db: &Db) -> Result<()> {
    // A new value each time tells a change announced while reading apart.
    db.set(DUE, &rand::random::<[u8; 8]>())?;
    Ok(())
}

/// Keeps the entropy pool that the main device sent.
pub(crate) fn keys(db: &Db, entropy_pool: &str) -> Result<()> {
    db.set(ENTROPY_POOL, entropy_pool.as_bytes())?;
    delete_key(db, KEYS_ASKED)?;
    due(db)
}

pub fn state(db: &Db, now: u64) -> Result<SyncState> {
    let Some(at) = number(db, PENDING)? else {
        return Ok(SyncState::Done);
    };
    Ok(if now.saturating_sub(at) > SLOW_AFTER {
        SyncState::Slow
    } else {
        SyncState::Pending
    })
}

fn number(db: &Db, key: &str) -> Result<Option<u64>> {
    Ok(db
        .get(key)?
        .and_then(|bytes| String::from_utf8(bytes).ok()?.parse().ok()))
}

fn delete_key(db: &Db, key: &str) -> Result<()> {
    db.run(|c| c.execute("DELETE FROM kv WHERE key = ?1", [key]))?;
    Ok(())
}

fn storage_key(db: &Db) -> Result<Option<StorageServiceKey>> {
    let pool = db
        .get(ENTROPY_POOL)?
        .and_then(|bytes| String::from_utf8(bytes).ok())
        .and_then(|text| text.parse::<AccountEntropyPool>().ok());
    Ok(pool.map(|pool| {
        StorageServiceKey::from_master_key(&MasterKey {
            inner: pool.derive_svr_key(),
        })
    }))
}

/// Reads the account's storage now and fetches its groups, for the command
/// line tool.
pub async fn read_now(client: &mut Client) -> Result<()> {
    due(&client.db)?;
    sync(client).await?;
    crate::groups::refresh_stale(client).await?;
    finish(&client.db)
}

/// Reads what has changed, if something has. A failure leaves it due.
pub(crate) async fn sync(client: &mut Client) -> Result<()> {
    let db = client.db.clone();
    let Some(announced) = db.get(DUE)? else {
        return Ok(());
    };
    let Some(key) = storage_key(&db)? else {
        if db.get(KEYS_ASKED)?.is_none() {
            let own = client.own_service_id();
            client
                .sender()
                .await?
                .send_sync_message_request(&own, request::Type::Keys)
                .await?;
            db.set(KEYS_ASKED, b"1")?;
        }
        return Ok(());
    };
    read(client, key).await?;
    // Still due if a change was announced meanwhile.
    db.run(|c| {
        c.execute(
            "DELETE FROM kv WHERE key = ?1 AND value = ?2",
            params![DUE, announced],
        )
    })?;
    Ok(())
}

/// Something was read or fetched: the first sync is not stuck.
pub(crate) fn progress(db: &Db) -> Result<()> {
    if db.get(PENDING)?.is_some() {
        db.set(PENDING, messages::now().to_string().as_bytes())?;
    }
    Ok(())
}

async fn read(client: &mut Client, key: StorageServiceKey) -> Result<()> {
    let db = client.db.clone();
    let service = StorageService::new(client.push_service.clone(), key).await?;
    let manifest = match number(&db, VERSION)? {
        Some(version) => service.manifest_if_changed(version).await,
        None => service.manifest().await.map(Some),
    };
    let manifest = match manifest {
        Ok(Some(manifest)) => manifest,
        Ok(None) => return Ok(()),
        // An account that has no storage has nothing to read.
        Err(StorageServiceError::Service(ServiceError::NotFoundError)) => return Ok(()),
        Err(error) => {
            // The key is not the account's any more: the main device is asked for it.
            if matches!(error, StorageServiceError::Invalid) {
                delete_key(&db, ENTROPY_POOL)?;
            }
            return Err(error.into());
        }
    };
    let wanted: Vec<Vec<u8>> = manifest
        .identifiers
        .iter()
        .filter(|id| {
            matches!(
                Type::try_from(id.r#type),
                Ok(Type::Contact | Type::Groupv2 | Type::Account)
            )
        })
        .map(|id| id.raw.clone())
        .collect();
    let kept = kept_ids(&db)?;
    let missing: Vec<Vec<u8>> = wanted
        .iter()
        .filter(|id| !kept.contains(*id))
        .cloned()
        .collect();
    for ids in missing.chunks(AT_ONCE) {
        let records = service
            .read_items(ids.to_vec(), Some(&manifest.record_ikm))
            .await?;
        keep(&db, &records)?;
        progress(&db)?;
    }
    let wanted: HashSet<Vec<u8>> = wanted.into_iter().collect();
    apply(&db, &client.own_service_id(), &wanted)?;
    db.set(VERSION, manifest.version.to_string().as_bytes())?;
    Ok(())
}

/// Ends the first sync once the storage has been read and the groups fetched.
pub(crate) fn finish(db: &Db) -> Result<()> {
    if db.get(DUE)?.is_none() && storage_key(db)?.is_some() {
        delete_key(db, PENDING)?;
    }
    Ok(())
}

fn kept_ids(db: &Db) -> Result<HashSet<Vec<u8>>> {
    Ok(db.run(|c| {
        c.prepare("SELECT id FROM storage_records")?
            .query_map([], |row| row.get(0))?
            .collect()
    })?)
}

pub(crate) fn keep(db: &Db, records: &[(Vec<u8>, StorageRecord)]) -> Result<()> {
    db.atomically(|c| {
        for (id, record) in records {
            c.execute(
                "INSERT OR REPLACE INTO storage_records (id, record) VALUES (?1, ?2)",
                params![id, record.encode_to_vec()],
            )?;
        }
        Ok(())
    })?;
    Ok(())
}

/// Makes the contacts and the chats' settings from the records that the
/// storage now has, `current`, and forgets the others.
pub(crate) fn apply(db: &Db, own: &ServiceId, current: &HashSet<Vec<u8>>) -> Result<()> {
    let transaction = db.transaction()?;
    for id in kept_ids(db)?.difference(current) {
        db.run(|c| c.execute("DELETE FROM storage_records WHERE id = ?1", [id]))?;
    }
    let records: Vec<Vec<u8>> = db.run(|c| {
        c.prepare("SELECT record FROM storage_records")?
            .query_map([], |row| row.get(0))?
            .collect()
    })?;
    let records: Vec<Record> = records
        .iter()
        .filter_map(|bytes| StorageRecord::decode(bytes.as_slice()).ok()?.record)
        .collect();
    let own = ChatId::Contact(*own);
    db.atomically(|c| {
        c.execute("DELETE FROM contacts", [])?;
        c.execute(
            "UPDATE chats SET pinned = NULL, muted_until = 0, archived = 0, marked_unread = 0,
             listed = NULLIF(listed, 1)",
            [],
        )?;
        for record in &records {
            match record {
                Record::Contact(contact) => apply_contact(c, contact)?,
                Record::GroupV2(group) => apply_group(c, group)?,
                Record::Account(account) => apply_account(c, &own, account)?,
                _ => {}
            }
        }
        Ok(())
    })?;
    // A chat begun by phone number is the account's, once the two are known to be one.
    for record in &records {
        if let Record::Contact(contact) = record
            && let Some(account) = contact_id(&contact.aci, &contact.aci_binary)
            && let Some(number) = number_id(contact)
        {
            crate::find::merge(db, &number, &account)?;
        }
    }
    transaction.commit()?;
    Ok(())
}

/// The account identifier of a contact: its account one, or else the one of
/// its phone number.
fn contact_id(text: &str, binary: &[u8]) -> Option<ServiceId> {
    ServiceId::parse_from_service_id_string(text).or_else(|| {
        Uuid::from_slice(binary)
            .ok()
            .filter(|uuid| !uuid.is_nil())
            .and_then(|uuid| ServiceId::parse_from_service_id_string(&uuid.to_string()))
    })
}

/// The identifier of a contact's phone number, which Signal's apps write
/// without its prefix, as text or as bytes.
fn number_id(contact: &ContactRecord) -> Option<ServiceId> {
    let bare = contact.pni.strip_prefix("PNI:").unwrap_or(&contact.pni);
    let uuid = Uuid::parse_str(bare)
        .or_else(|_| Uuid::from_slice(&contact.pni_binary))
        .ok()
        .filter(|uuid| !uuid.is_nil())?;
    Some(Pni::from(uuid).into())
}

fn full_name(given: &str, family: &str) -> Option<String> {
    let name = format!("{given} {family}").trim().to_owned();
    (!name.is_empty()).then_some(name)
}

fn apply_contact(c: &Connection, contact: &ContactRecord) -> rusqlite::Result<()> {
    let id = contact_id(&contact.aci, &contact.aci_binary).or_else(|| number_id(contact));
    let Some(id) = id else {
        return Ok(());
    };
    let number = Some(contact.e164.clone()).filter(|number| !number.is_empty());
    let address_book = full_name(&contact.system_given_name, &contact.system_family_name);
    let in_address_book = address_book.is_some();
    // The order of decision 010.
    let name = contact
        .nickname
        .as_ref()
        .and_then(|name| full_name(&name.given, &name.family))
        .or(address_book)
        .or_else(|| full_name(&contact.given_name, &contact.family_name))
        .or_else(|| {
            Some(contact.username.clone()).filter(|name| number.is_none() && !name.is_empty())
        });
    let listed = !contact.hidden
        && !contact.blocked
        && contact.unregistered_at_timestamp == 0
        && (contact.whitelisted || in_address_book);
    c.execute(
        "INSERT OR REPLACE INTO contacts (id, name, number, listed) VALUES (?1, ?2, ?3, ?4)",
        params![id.service_id_string(), name, number, listed],
    )?;
    set_chat(
        c,
        &ChatId::Contact(id),
        contact.whitelisted,
        contact.muted_until_timestamp,
        contact.archived,
        contact.marked_unread,
    )
}

fn apply_group(c: &Connection, group: &GroupV2Record) -> rusqlite::Result<()> {
    let Ok(key) = <[u8; 32]>::try_from(group.master_key.as_slice()) else {
        return Ok(());
    };
    let chat = ChatId::Group(key);
    let shown = group.whitelisted && !group.blocked;
    if shown {
        // Not if it was removed here (0): it stays away.
        c.execute(
            "INSERT INTO chats (id, accepted, listed) VALUES (?1, 1, 1)
             ON CONFLICT (id) DO UPDATE SET listed = COALESCE(listed, 1)",
            [chat.to_text()],
        )?;
        // No state yet, so it is fetched.
        c.execute(
            "INSERT OR IGNORE INTO group_state (chat_id)
             SELECT id FROM chats WHERE id = ?1 AND listed",
            [chat.to_text()],
        )?;
    }
    set_chat(
        c,
        &chat,
        shown,
        group.muted_until_timestamp,
        group.archived,
        group.marked_unread,
    )
}

/// What the user has set for a chat. A chat that the phone does not have yet is
/// made only if there is something to say about it.
fn set_chat(
    c: &Connection,
    chat: &ChatId,
    accepted: bool,
    muted_until: u64,
    archived: bool,
    marked_unread: bool,
) -> rusqlite::Result<()> {
    if !(accepted || muted_until > 0 || archived || marked_unread) {
        return Ok(());
    }
    // "For good" is the largest number there is, which SQLite cannot hold.
    let muted_until = i64::try_from(muted_until).unwrap_or(i64::MAX);
    c.execute(
        "INSERT INTO chats (id, accepted, muted_until, archived, marked_unread)
         VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT (id) DO UPDATE SET accepted = MAX(accepted, ?2), muted_until = ?3,
             archived = ?4, marked_unread = ?5",
        params![
            chat.to_text(),
            accepted,
            muted_until,
            archived,
            marked_unread
        ],
    )?;
    Ok(())
}

fn apply_account(c: &Connection, own: &ChatId, account: &AccountRecord) -> rusqlite::Result<()> {
    set_chat(
        c,
        own,
        true,
        0,
        account.note_to_self_archived,
        account.note_to_self_marked_unread,
    )?;
    for (position, pinned) in account.pinned_conversations.iter().enumerate() {
        let chat = match &pinned.identifier {
            Some(Pinned::Contact(contact)) => {
                ServiceId::parse_from_service_id_string(&contact.service_id)
                    .or_else(|| ServiceId::parse_from_service_id_binary(&contact.service_id_binary))
                    .map(ChatId::Contact)
            }
            Some(Pinned::GroupMasterKey(key)) => key.as_slice().try_into().ok().map(ChatId::Group),
            _ => None,
        };
        if let Some(chat) = chat {
            c.execute(
                "INSERT INTO chats (id, accepted, pinned) VALUES (?1, 1, ?2)
                 ON CONFLICT (id) DO UPDATE SET pinned = ?2",
                params![chat.to_text(), position as i64],
            )?;
        }
    }
    Ok(())
}
