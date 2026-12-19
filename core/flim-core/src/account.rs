// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

//! The Signal account this device is linked to.

use libsignal_core::{DeviceId, E164};
use libsignal_protocol::{Aci, Pni, ProtocolAddress};
use libsignal_service::configuration::ServiceCredentials;
use serde::{Deserialize, Serialize};
use uuid::Uuid;
use zkgroup::profiles::ProfileKey;

use crate::{Error, Result, db::Db};

const KEY: &str = "account";
const UNLINKED: &str = "unlinked";

#[derive(Clone, Serialize, Deserialize)]
pub struct Account {
    pub aci: Uuid,
    pub pni: Uuid,
    pub phone_number: String,
    pub password: String,
    pub device_id: u8,
    pub registration_id: u32,
    pub pni_registration_id: u32,
    pub profile_key: [u8; 32],
    pub device_name: String,
}

impl Account {
    pub fn load(db: &Db) -> Result<Option<Self>> {
        Ok(match db.get(KEY)? {
            Some(bytes) => Some(serde_json::from_slice(&bytes)?),
            None => None,
        })
    }

    pub fn require(db: &Db) -> Result<Self> {
        Self::load(db)?.ok_or(Error::NotLinked)
    }

    pub fn save(&self, db: &Db) -> Result<()> {
        db.set(KEY, &serde_json::to_vec(self)?)?;
        Ok(())
    }

    pub fn aci(&self) -> Aci {
        Aci::from(self.aci)
    }

    pub fn pni(&self) -> Pni {
        Pni::from(self.pni)
    }

    pub fn device_id(&self) -> Result<DeviceId> {
        DeviceId::try_from(u32::from(self.device_id)).map_err(|_| Error::Invalid("device id"))
    }

    pub fn profile_key(&self) -> ProfileKey {
        ProfileKey::create(self.profile_key)
    }

    pub fn address(&self) -> Result<ProtocolAddress> {
        Ok(ProtocolAddress::new(
            libsignal_protocol::ServiceId::from(self.aci()).service_id_string(),
            self.device_id()?,
        ))
    }

    pub fn credentials(&self) -> Result<ServiceCredentials> {
        Ok(ServiceCredentials {
            aci: Some(self.aci),
            pni: Some(self.pni),
            phonenumber: self
                .phone_number
                .parse::<E164>()
                .map_err(|_| Error::Invalid("phone number"))?,
            password: Some(self.password.clone()),
            device_id: Some(self.device_id()?),
        })
    }
}

/// Signal no longer accepts this device (decision 009): it was removed from
/// the account's list of linked devices. What is on the phone stays readable.
pub fn mark_unlinked(db: &Db) -> Result<()> {
    db.set(UNLINKED, b"1")?;
    Ok(())
}

pub fn is_unlinked(db: &Db) -> Result<bool> {
    Ok(db.get(UNLINKED)?.is_some())
}

pub fn clear_unlinked(db: &Db) -> Result<()> {
    db.run(|c| c.execute("DELETE FROM kv WHERE key = ?1", [UNLINKED]))?;
    Ok(())
}
