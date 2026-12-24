// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

//! Signal groups. Only what sending and blocking need, so far (decision 014).

use libsignal_service::{
    groups_v2::{Group, GroupsManager, InMemoryCredentialsCache, decrypt_group},
    push_service::ServiceError,
};
use zkgroup::groups::{GroupMasterKey, GroupSecretParams};

use crate::{Error, Result, client::Client, db::Db, messages::ChatId};

pub type MasterKey = [u8; 32];

/// The identifier by which Signal's block list names a group.
pub fn group_id(master_key: &MasterKey) -> [u8; 32] {
    GroupSecretParams::derive_from_master_key(GroupMasterKey::new(*master_key))
        .get_group_identifier()
}

/// What asks Signal's group service for the user.
pub(crate) async fn manager(
    client: &mut Client,
) -> Result<GroupsManager<InMemoryCredentialsCache>> {
    let service_ids = libsignal_service::push_service::ServiceIds {
        aci: client.account.aci,
        pni: client.account.pni,
    };
    Ok(GroupsManager::new(
        service_ids,
        client.push_service.clone(),
        client.unidentified_socket().await?,
        InMemoryCredentialsCache::default(),
        client.configuration().zkgroup_server_public_params,
    ))
}

/// Fetches a group's current state from Signal.
pub async fn fetch(client: &mut Client, master_key: &MasterKey) -> Result<Group> {
    fetch_with(&mut manager(client).await?, master_key).await
}

async fn fetch_with(
    manager: &mut GroupsManager<InMemoryCredentialsCache>,
    master_key: &MasterKey,
) -> Result<Group> {
    let encrypted = manager
        .fetch_encrypted_group(&mut rand::rng(), master_key)
        .await?;
    Ok(decrypt_group(master_key, encrypted)?)
}

/// The group chat that Signal's identifier for a group names, if there is one.
pub fn chat_of_group_id(db: &Db, group_id_bytes: &[u8]) -> Result<Option<ChatId>> {
    let chats: Vec<String> = db.run(|c| {
        c.prepare("SELECT id FROM chats WHERE id LIKE 'g:%'")?
            .query_map([], |row| row.get(0))?
            .collect()
    })?;
    for chat in chats {
        let Ok(ChatId::Group(key)) = ChatId::parse(&chat) else {
            continue;
        };
        if group_id(&key).as_slice() == group_id_bytes {
            return Ok(Some(ChatId::Group(key)));
        }
    }
    Ok(None)
}

/// Not 0, which is for what the user removed: the next read of the storage
/// lists the group again if the user is back in it, or the refusal was only
/// this device being unlinked.
pub(crate) fn unlist(db: &Db, chat: &ChatId) -> Result<()> {
    db.run(|c| {
        c.execute(
            "UPDATE chats SET listed = NULL WHERE id = ?1",
            [chat.to_text()],
        )
    })?;
    Ok(())
}

/// Fetches the groups whose state is older than a message has said, and
/// keeps the new state with a line for each change. A group that cannot be
/// fetched now is tried at the next call.
pub async fn refresh_stale(client: &mut Client) -> Result<usize> {
    let mut refreshed = 0;
    let own = client.own_service_id().service_id_string();
    let stale = crate::group_state::stale(&client.db)?;
    if stale.is_empty() {
        return Ok(0);
    }
    let mut manager = manager(client).await?;
    for chat in stale {
        let ChatId::Group(key) = chat else { continue };
        match fetch_with(&mut manager, &key).await {
            Ok(group) => {
                let state = crate::group_state::GroupState::from_group(&group);
                crate::group_state::update(&client.db, &chat, &state, crate::messages::now())?;
                if !state.members.iter().any(|member| member.id == own) {
                    unlist(&client.db, &chat)?;
                }
                crate::storage::progress(&client.db)?;
                refreshed += 1;
            }
            // Not a member any more: there is nothing to fetch again.
            Err(Error::Service(error)) if matches!(*error, ServiceError::Unauthorized) => {
                unlist(&client.db, &chat)?;
                client.db.run(|c| {
                    c.execute(
                        "DELETE FROM group_state WHERE chat_id = ?1 AND state IS NULL",
                        [chat.to_text()],
                    )
                })?;
            }
            Err(error) => {
                tracing::warn!(kind = ?std::mem::discriminant(&error), "group not refreshed");
            }
        }
    }
    Ok(refreshed)
}
