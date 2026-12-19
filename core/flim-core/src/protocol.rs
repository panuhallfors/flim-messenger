// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only
// Store semantics follow presage-store-sqlite (AGPL-3.0), which follows Whisperfish.

//! libsignal's encryption state, kept in Flim's database.

use std::sync::Arc;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use libsignal_protocol::{
    CiphertextMessageType, DeviceId, Direction, GenericSignedPreKey, IdentityChange, IdentityKey,
    IdentityKeyPair, IdentityKeyStore, KyberPreKeyId, KyberPreKeyRecord, KyberPreKeyStore,
    PreKeyId, PreKeyRecord, PreKeyStore, ProtocolAddress, ProtocolStore, PublicKey,
    SenderKeyRecord, SenderKeyStore, ServiceId, SessionRecord, SessionStore, SignalProtocolError,
    SignedPreKeyId, SignedPreKeyRecord, SignedPreKeyStore,
};
use libsignal_service::{
    pre_keys::{KyberPreKeyStoreExt, PreKeysStore, SignedPreKeyStoreExt},
    push_service::DEFAULT_DEVICE_ID,
    session_store::SessionStoreExt,
};
use rusqlite::{OptionalExtension, params};
use uuid::Uuid;

use crate::db::Db;

type Result<T> = std::result::Result<T, SignalProtocolError>;

/// Signal keeps separate keys for the account and for the phone number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Identity {
    Aci,
    Pni,
}

impl Identity {
    fn name(self) -> &'static str {
        match self {
            Self::Aci => "aci",
            Self::Pni => "pni",
        }
    }

    pub(crate) fn key_pair_key(self) -> &'static str {
        match self {
            Self::Aci => "identity_key_pair_aci",
            Self::Pni => "identity_key_pair_pni",
        }
    }

    fn registration_id_key(self) -> &'static str {
        match self {
            Self::Aci => "registration_id_aci",
            Self::Pni => "registration_id_pni",
        }
    }
}

#[derive(Clone)]
pub struct Store {
    db: Arc<Db>,
    identity: Identity,
}

fn failed(error: rusqlite::Error) -> SignalProtocolError {
    SignalProtocolError::InvalidState("database", error.to_string())
}

impl Store {
    pub fn new(db: Arc<Db>, identity: Identity) -> Self {
        Self { db, identity }
    }

    pub fn set_registration_id(&self, id: u32) -> crate::Result<()> {
        self.db
            .set(self.identity.registration_id_key(), &id.to_be_bytes())?;
        Ok(())
    }

    pub fn set_identity_key_pair(&self, key_pair: &IdentityKeyPair) -> crate::Result<()> {
        self.db
            .set(self.identity.key_pair_key(), &key_pair.serialize())?;
        Ok(())
    }

    fn stored(&self, key: &str) -> Result<Vec<u8>> {
        self.db
            .get(key)
            .map_err(failed)?
            .ok_or_else(|| SignalProtocolError::InvalidState("database", format!("no {key}")))
    }

    /// The `record` column of the row with this id, in one of the key tables.
    fn record(&self, table: &str, id: u32) -> Result<Option<Vec<u8>>> {
        self.db
            .run(|c| {
                c.query_row(
                    &format!("SELECT record FROM {table} WHERE identity = ?1 AND id = ?2"),
                    params![self.identity.name(), id],
                    |row| row.get(0),
                )
                .optional()
            })
            .map_err(failed)
    }

    fn records(&self, table: &str, filter: &str) -> Result<Vec<Vec<u8>>> {
        self.db
            .run(|c| {
                c.prepare(&format!(
                    "SELECT record FROM {table} WHERE identity = ?1 {filter}"
                ))?
                .query_map([self.identity.name()], |row| row.get(0))?
                .collect()
            })
            .map_err(failed)
    }

    fn save_record(&self, table: &str, id: u32, record: &[u8]) -> Result<()> {
        self.db
            .run(|c| {
                c.execute(
                    &format!(
                        "INSERT INTO {table} (identity, id, record) VALUES (?1, ?2, ?3)
                         ON CONFLICT (identity, id) DO UPDATE SET record = ?3"
                    ),
                    params![self.identity.name(), id, record],
                )
            })
            .map_err(failed)?;
        Ok(())
    }

    fn remove(&self, table: &str, id: u32) -> Result<()> {
        self.db
            .run(|c| {
                c.execute(
                    &format!("DELETE FROM {table} WHERE identity = ?1 AND id = ?2"),
                    params![self.identity.name(), id],
                )
            })
            .map_err(failed)?;
        Ok(())
    }

    fn metadata<T: rusqlite::types::FromSql>(&self, column: &str) -> Result<T> {
        self.db
            .run(|c| {
                c.query_row(
                    &format!("SELECT {column} FROM pre_key_metadata WHERE identity = ?1"),
                    [self.identity.name()],
                    |row| row.get(0),
                )
            })
            .map_err(failed)
    }

    fn set_metadata(&self, column: &str, value: impl rusqlite::ToSql) -> Result<()> {
        self.db
            .run(|c| {
                c.execute(
                    &format!("UPDATE pre_key_metadata SET {column} = ?2 WHERE identity = ?1"),
                    params![self.identity.name(), value],
                )
            })
            .map_err(failed)?;
        Ok(())
    }

    fn mark_stale(&self, table: &str, filter: &str, at: DateTime<Utc>) -> Result<()> {
        self.db
            .run(|c| {
                c.execute(
                    &format!(
                        "UPDATE {table} SET stale_at = ?2
                         WHERE identity = ?1 AND stale_at IS NULL {filter}"
                    ),
                    params![self.identity.name(), at.timestamp_millis()],
                )
            })
            .map_err(failed)?;
        Ok(())
    }

    /// Deletes the oldest stale one-time keys, keeping at least `keep` keys.
    fn delete_stale(
        &self,
        table: &str,
        filter: &str,
        before: DateTime<Utc>,
        keep: usize,
    ) -> Result<()> {
        self.db
            .atomically(|c| {
                let fresh: i64 = c.query_row(
                    &format!(
                        "SELECT COUNT(*) FROM {table}
                         WHERE identity = ?1 AND stale_at IS NULL {filter}"
                    ),
                    [self.identity.name()],
                    |row| row.get(0),
                )?;
                let old: Vec<u32> = c
                    .prepare(&format!(
                        "SELECT id FROM {table}
                         WHERE identity = ?1 AND stale_at < ?2 {filter}
                         ORDER BY stale_at, id"
                    ))?
                    .query_map(
                        params![self.identity.name(), before.timestamp_millis()],
                        |row| row.get(0),
                    )?
                    .collect::<rusqlite::Result<_>>()?;
                let fresh = usize::try_from(fresh).unwrap_or(0);
                let surplus = old.len().saturating_sub(keep.saturating_sub(fresh));
                for id in &old[..surplus] {
                    c.execute(
                        &format!("DELETE FROM {table} WHERE identity = ?1 AND id = ?2"),
                        params![self.identity.name(), id],
                    )?;
                }
                Ok(())
            })
            .map_err(failed)
    }
}

impl ProtocolStore for Store {}

#[async_trait(?Send)]
impl SessionStore for Store {
    async fn load_session(&self, address: &ProtocolAddress) -> Result<Option<SessionRecord>> {
        let record: Option<Vec<u8>> = self
            .db
            .run(|c| {
                c.query_row(
                    "SELECT record FROM sessions
                     WHERE identity = ?1 AND address = ?2 AND device_id = ?3",
                    params![
                        self.identity.name(),
                        address.name(),
                        u32::from(address.device_id())
                    ],
                    |row| row.get(0),
                )
                .optional()
            })
            .map_err(failed)?;
        record.map(|r| SessionRecord::deserialize(&r)).transpose()
    }

    async fn store_session(
        &mut self,
        address: &ProtocolAddress,
        record: &SessionRecord,
    ) -> Result<()> {
        let record = record.serialize()?;
        self.db
            .run(|c| {
                c.execute(
                    "INSERT INTO sessions (identity, address, device_id, record)
                     VALUES (?1, ?2, ?3, ?4)
                     ON CONFLICT (identity, address, device_id) DO UPDATE SET record = ?4",
                    params![
                        self.identity.name(),
                        address.name(),
                        u32::from(address.device_id()),
                        record
                    ],
                )
            })
            .map_err(failed)?;
        Ok(())
    }
}

#[async_trait(?Send)]
impl SessionStoreExt for Store {
    async fn get_sub_device_sessions(&self, name: &ServiceId) -> Result<Vec<DeviceId>> {
        let ids: Vec<u32> = self
            .db
            .run(|c| {
                c.prepare(
                    "SELECT device_id FROM sessions
                     WHERE identity = ?1 AND address = ?2 AND device_id != ?3",
                )?
                .query_map(
                    params![
                        self.identity.name(),
                        name.service_id_string(),
                        u32::from(*DEFAULT_DEVICE_ID)
                    ],
                    |row| row.get(0),
                )?
                .collect()
            })
            .map_err(failed)?;
        Ok(ids
            .into_iter()
            .filter_map(|id| DeviceId::try_from(id).ok())
            .collect())
    }

    async fn delete_session(&self, address: &ProtocolAddress) -> Result<()> {
        self.db
            .run(|c| {
                c.execute(
                    "DELETE FROM sessions WHERE identity = ?1 AND address = ?2 AND device_id = ?3",
                    params![
                        self.identity.name(),
                        address.name(),
                        u32::from(address.device_id())
                    ],
                )
            })
            .map_err(failed)?;
        Ok(())
    }

    async fn delete_all_sessions(&self, name: &ServiceId) -> Result<usize> {
        self.db
            .run(|c| {
                c.execute(
                    "DELETE FROM sessions WHERE identity = ?1 AND address = ?2",
                    params![self.identity.name(), name.service_id_string()],
                )
            })
            .map_err(failed)
    }
}

#[async_trait(?Send)]
impl IdentityKeyStore for Store {
    async fn get_identity_key_pair(&self) -> Result<IdentityKeyPair> {
        IdentityKeyPair::try_from(&*self.stored(self.identity.key_pair_key())?)
    }

    async fn get_local_registration_id(&self) -> Result<u32> {
        let bytes = self.stored(self.identity.registration_id_key())?;
        let bytes = bytes.try_into().map_err(|_| {
            SignalProtocolError::InvalidState("database", "bad registration id".into())
        })?;
        Ok(u32::from_be_bytes(bytes))
    }

    async fn save_identity(
        &mut self,
        address: &ProtocolAddress,
        identity: &IdentityKey,
    ) -> Result<IdentityChange> {
        let previous = self.get_identity(address).await?;
        self.db
            .run(|c| {
                c.execute(
                    "INSERT INTO identities (identity, address, record) VALUES (?1, ?2, ?3)
                     ON CONFLICT (identity, address) DO UPDATE SET record = ?3",
                    params![
                        self.identity.name(),
                        address.name(),
                        identity.serialize().to_vec()
                    ],
                )
            })
            .map_err(failed)?;
        Ok(match previous {
            Some(previous) if previous != *identity => {
                // A line in the chat, and a verified mark is withdrawn
                // (decision 015). Only a person's key, never our own.
                if self.identity == Identity::Aci {
                    crate::conversation::key_changed(&self.db, address.name()).map_err(|_| {
                        SignalProtocolError::InvalidState("database", "identity change".into())
                    })?;
                }
                IdentityChange::ReplacedExisting
            }
            _ => IdentityChange::NewOrUnchanged,
        })
    }

    /// A changed key is accepted, as Signal does. Asking for confirmation after
    /// a change of a verified person's number comes with decision 015.
    async fn is_trusted_identity(
        &self,
        _address: &ProtocolAddress,
        _identity: &IdentityKey,
        _direction: Direction,
    ) -> Result<bool> {
        Ok(true)
    }

    async fn get_identity(&self, address: &ProtocolAddress) -> Result<Option<IdentityKey>> {
        let record: Option<Vec<u8>> = self
            .db
            .run(|c| {
                c.query_row(
                    "SELECT record FROM identities WHERE identity = ?1 AND address = ?2",
                    params![self.identity.name(), address.name()],
                    |row| row.get(0),
                )
                .optional()
            })
            .map_err(failed)?;
        record.map(|r| IdentityKey::decode(&r)).transpose()
    }
}

#[async_trait(?Send)]
impl PreKeyStore for Store {
    async fn get_pre_key(&self, id: PreKeyId) -> Result<PreKeyRecord> {
        let record = self
            .record("pre_keys", id.into())?
            .ok_or(SignalProtocolError::InvalidPreKeyId)?;
        PreKeyRecord::deserialize(&record)
    }

    async fn save_pre_key(&mut self, id: PreKeyId, record: &PreKeyRecord) -> Result<()> {
        self.save_record("pre_keys", id.into(), &record.serialize()?)
    }

    async fn remove_pre_key(&mut self, id: PreKeyId) -> Result<()> {
        self.remove("pre_keys", id.into())
    }
}

#[async_trait(?Send)]
impl SignedPreKeyStore for Store {
    async fn get_signed_pre_key(&self, id: SignedPreKeyId) -> Result<SignedPreKeyRecord> {
        let record = self
            .record("signed_pre_keys", id.into())?
            .ok_or(SignalProtocolError::InvalidSignedPreKeyId)?;
        SignedPreKeyRecord::deserialize(&record)
    }

    async fn save_signed_pre_key(
        &mut self,
        id: SignedPreKeyId,
        record: &SignedPreKeyRecord,
    ) -> Result<()> {
        self.save_record("signed_pre_keys", id.into(), &record.serialize()?)
    }
}

#[async_trait(?Send)]
impl SignedPreKeyStoreExt for Store {
    async fn load_signed_pre_keys(&self) -> Result<Vec<SignedPreKeyRecord>> {
        self.records("signed_pre_keys", "")?
            .iter()
            .map(|r| SignedPreKeyRecord::deserialize(r))
            .collect()
    }

    async fn remove_signed_pre_key(&mut self, id: SignedPreKeyId) -> Result<()> {
        self.remove("signed_pre_keys", id.into())
    }
}

#[async_trait(?Send)]
impl KyberPreKeyStore for Store {
    async fn get_kyber_pre_key(&self, id: KyberPreKeyId) -> Result<KyberPreKeyRecord> {
        let record = self
            .record("kyber_pre_keys", id.into())?
            .ok_or(SignalProtocolError::InvalidKyberPreKeyId)?;
        KyberPreKeyRecord::deserialize(&record)
    }

    async fn save_kyber_pre_key(
        &mut self,
        id: KyberPreKeyId,
        record: &KyberPreKeyRecord,
    ) -> Result<()> {
        self.save_record("kyber_pre_keys", id.into(), &record.serialize()?)
    }

    /// A one-time key is deleted. A last-resort key stays, and the base key
    /// that used it is remembered so that the message cannot be replayed.
    async fn mark_kyber_pre_key_used(
        &mut self,
        id: KyberPreKeyId,
        signed_id: SignedPreKeyId,
        base_key: &PublicKey,
    ) -> Result<()> {
        let id = u32::from(id);
        let replayed = self
            .db
            .atomically(|c| {
                let deleted = c.execute(
                    "DELETE FROM kyber_pre_keys
                     WHERE identity = ?1 AND id = ?2 AND last_resort = 0",
                    params![self.identity.name(), id],
                )?;
                if deleted > 0 {
                    return Ok(false);
                }
                let added = c.execute(
                    "INSERT OR IGNORE INTO base_keys_seen VALUES (?1, ?2, ?3, ?4)",
                    params![
                        self.identity.name(),
                        id,
                        u32::from(signed_id),
                        base_key.serialize().to_vec()
                    ],
                )?;
                Ok(added == 0)
            })
            .map_err(failed)?;
        if replayed {
            return Err(SignalProtocolError::InvalidMessage(
                CiphertextMessageType::PreKey,
                "reused base key".to_owned(),
            ));
        }
        Ok(())
    }
}

#[async_trait(?Send)]
impl KyberPreKeyStoreExt for Store {
    async fn store_last_resort_kyber_pre_key(
        &mut self,
        id: KyberPreKeyId,
        record: &KyberPreKeyRecord,
    ) -> Result<()> {
        let record = record.serialize()?;
        self.db
            .run(|c| {
                c.execute(
                    "INSERT INTO kyber_pre_keys (identity, id, record, last_resort)
                     VALUES (?1, ?2, ?3, 1)
                     ON CONFLICT (identity, id) DO UPDATE SET record = ?3, last_resort = 1",
                    params![self.identity.name(), u32::from(id), record],
                )
            })
            .map_err(failed)?;
        Ok(())
    }

    async fn load_last_resort_kyber_pre_keys(&self) -> Result<Vec<KyberPreKeyRecord>> {
        self.records("kyber_pre_keys", "AND last_resort = 1")?
            .iter()
            .map(|r| KyberPreKeyRecord::deserialize(r))
            .collect()
    }

    async fn remove_kyber_pre_key(&mut self, id: KyberPreKeyId) -> Result<()> {
        self.remove("kyber_pre_keys", id.into())
    }

    async fn mark_stale_one_time_kyber_pre_keys(&mut self, at: DateTime<Utc>) -> Result<()> {
        self.mark_stale("kyber_pre_keys", "AND last_resort = 0", at)
    }

    async fn delete_all_stale_one_time_kyber_pre_keys(
        &mut self,
        before: DateTime<Utc>,
        keep: usize,
    ) -> Result<()> {
        self.delete_stale("kyber_pre_keys", "AND last_resort = 0", before, keep)
    }
}

#[async_trait(?Send)]
impl PreKeysStore for Store {
    async fn last_pre_key_id(&self) -> Result<u32> {
        self.metadata("last_pre_key_id")
    }

    async fn last_signed_pre_key_id(&self) -> Result<u32> {
        self.metadata("last_signed_pre_key_id")
    }

    async fn last_pq_pre_key_id(&self) -> Result<u32> {
        self.metadata("last_kyber_pre_key_id")
    }

    async fn set_last_pre_key_id(&mut self, id: u32) -> Result<()> {
        self.set_metadata("last_pre_key_id", id)
    }

    async fn set_last_signed_pre_key_id(&mut self, id: u32) -> Result<()> {
        self.set_metadata("last_signed_pre_key_id", id)
    }

    async fn set_last_pq_pre_key_id(&mut self, id: u32) -> Result<()> {
        self.set_metadata("last_kyber_pre_key_id", id)
    }

    async fn active_signed_prekey_id(&self) -> Result<Option<SignedPreKeyId>> {
        let id: Option<u32> = self.metadata("active_signed_pre_key_id")?;
        Ok(id.map(Into::into))
    }

    async fn active_last_resort_kyber_prekey_id(&self) -> Result<Option<KyberPreKeyId>> {
        let id: Option<u32> = self.metadata("active_kyber_pre_key_id")?;
        Ok(id.map(Into::into))
    }

    async fn set_active_signed_prekey_id(&mut self, id: SignedPreKeyId) -> Result<()> {
        self.set_metadata("active_signed_pre_key_id", u32::from(id))
    }

    async fn set_active_last_resort_kyber_prekey_id(&mut self, id: KyberPreKeyId) -> Result<()> {
        self.set_metadata("active_kyber_pre_key_id", u32::from(id))
    }

    async fn last_prekey_rotation(&self) -> Result<Option<DateTime<Utc>>> {
        let at: Option<i64> = self.metadata("rotated_at")?;
        Ok(at.and_then(DateTime::from_timestamp_millis))
    }

    async fn set_last_prekey_rotation(&mut self, at: DateTime<Utc>) -> Result<()> {
        self.set_metadata("rotated_at", at.timestamp_millis())
    }

    async fn mark_stale_one_time_ec_pre_keys(&mut self, at: DateTime<Utc>) -> Result<()> {
        self.mark_stale("pre_keys", "", at)
    }

    async fn delete_all_stale_one_time_ec_pre_keys(
        &mut self,
        before: DateTime<Utc>,
        keep: usize,
    ) -> Result<()> {
        self.delete_stale("pre_keys", "", before, keep)
    }
}

#[async_trait(?Send)]
impl SenderKeyStore for Store {
    async fn store_sender_key(
        &mut self,
        sender: &ProtocolAddress,
        distribution_id: Uuid,
        record: &SenderKeyRecord,
    ) -> Result<()> {
        let record = record.serialize()?;
        self.db
            .run(|c| {
                c.execute(
                    "INSERT INTO sender_keys (identity, address, device_id, distribution_id, record)
                     VALUES (?1, ?2, ?3, ?4, ?5)
                     ON CONFLICT (identity, address, device_id, distribution_id)
                     DO UPDATE SET record = ?5",
                    params![
                        self.identity.name(),
                        sender.name(),
                        u32::from(sender.device_id()),
                        distribution_id.to_string(),
                        record
                    ],
                )
            })
            .map_err(failed)?;
        Ok(())
    }

    async fn load_sender_key(
        &mut self,
        sender: &ProtocolAddress,
        distribution_id: Uuid,
    ) -> Result<Option<SenderKeyRecord>> {
        let record: Option<Vec<u8>> = self
            .db
            .run(|c| {
                c.query_row(
                    "SELECT record FROM sender_keys
                     WHERE identity = ?1 AND address = ?2 AND device_id = ?3
                     AND distribution_id = ?4",
                    params![
                        self.identity.name(),
                        sender.name(),
                        u32::from(sender.device_id()),
                        distribution_id.to_string()
                    ],
                    |row| row.get(0),
                )
                .optional()
            })
            .map_err(failed)?;
        record.map(|r| SenderKeyRecord::deserialize(&r)).transpose()
    }
}
