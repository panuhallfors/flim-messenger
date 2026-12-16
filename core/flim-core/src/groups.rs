// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

//! Signal groups. Only what sending and blocking need, so far (decision 014).

use libsignal_service::groups_v2::{Group, GroupsManager, InMemoryCredentialsCache, decrypt_group};
use zkgroup::groups::{GroupMasterKey, GroupSecretParams};

use crate::{Result, client::Client};

pub type MasterKey = [u8; 32];

/// The identifier by which Signal's block list names a group.
pub fn group_id(master_key: &MasterKey) -> [u8; 32] {
    GroupSecretParams::derive_from_master_key(GroupMasterKey::new(*master_key))
        .get_group_identifier()
}

/// Fetches a group's current state from Signal.
pub async fn fetch(client: &mut Client, master_key: &MasterKey) -> Result<Group> {
    let service_ids = libsignal_service::push_service::ServiceIds {
        aci: client.account.aci,
        pni: client.account.pni,
    };
    let mut manager = GroupsManager::new(
        service_ids,
        client.push_service.clone(),
        client.unidentified_socket().await?,
        InMemoryCredentialsCache::default(),
        client.configuration().zkgroup_server_public_params,
    );
    let encrypted = manager
        .fetch_encrypted_group(&mut rand::rng(), master_key)
        .await?;
    Ok(decrypt_group(master_key, encrypted)?)
}
