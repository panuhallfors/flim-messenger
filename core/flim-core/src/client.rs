// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

//! An open, linked device and its connections to Signal.

use std::sync::Arc;

use libsignal_core::ServiceIdKind;
use libsignal_protocol::{IdentityKeyStore, ServiceId};
use libsignal_service::{
    AccountManager,
    cipher::ServiceCipher,
    configuration::{ServiceConfiguration, SignalServers},
    encrypt_device_name,
    push_service::PushService,
    sender::MessageSender,
    websocket::{
        Identified, SignalWebSocket, Unidentified,
        account::{AccountAttributes, DeviceCapabilities},
    },
};

use crate::{
    Result, USER_AGENT,
    account::Account,
    db::Db,
    protocol::{Identity, Store},
};

const SERVERS: SignalServers = SignalServers::Production;

pub struct Client {
    pub db: Arc<Db>,
    pub account: Account,
    pub(crate) push_service: PushService,
    identified: Option<SignalWebSocket<Identified>>,
    unidentified: Option<SignalWebSocket<Unidentified>>,
}

impl Client {
    /// Opens a linked device. Nothing is connected until it is needed.
    pub fn open(db: Arc<Db>) -> Result<Self> {
        let account = Account::require(&db)?;
        let push_service = PushService::new(SERVERS, Some(account.credentials()?), USER_AGENT);
        Ok(Self {
            db,
            account,
            push_service,
            identified: None,
            unidentified: None,
        })
    }

    pub(crate) fn configuration(&self) -> ServiceConfiguration {
        SERVERS.into()
    }

    pub(crate) fn store(&self, identity: Identity) -> Store {
        Store::new(self.db.clone(), identity)
    }

    pub(crate) fn cipher(&self, identity: Identity) -> Result<ServiceCipher<Store>> {
        Ok(ServiceCipher::new(
            self.store(identity),
            self.configuration().unidentified_sender_trust_roots,
            self.account.address()?,
        ))
    }

    /// The authenticated connection. Signal keeps one per device.
    pub(crate) async fn identified_socket(&mut self) -> Result<SignalWebSocket<Identified>> {
        if let Some(socket) = self.identified.as_ref().filter(|s| !s.is_closed()) {
            return Ok(socket.clone());
        }
        let socket: SignalWebSocket<Identified> = self
            .push_service
            .ws(
                "/v1/websocket/",
                "/v1/keepalive",
                &[("X-Signal-Receive-Stories", "false")],
                Some(self.account.credentials()?),
            )
            .await?;
        self.identified = Some(socket.clone());
        Ok(socket)
    }

    /// A connection whose incoming messages nothing has read yet: they can be
    /// taken only once from each.
    pub(crate) async fn receiving_socket(&mut self) -> Result<SignalWebSocket<Identified>> {
        if self
            .identified
            .as_ref()
            .is_some_and(SignalWebSocket::is_used)
        {
            self.identified = None;
        }
        self.identified_socket().await
    }

    pub(crate) async fn unidentified_socket(&mut self) -> Result<SignalWebSocket<Unidentified>> {
        if let Some(socket) = self.unidentified.as_ref().filter(|s| !s.is_closed()) {
            return Ok(socket.clone());
        }
        let socket: SignalWebSocket<Unidentified> = PushService::new(SERVERS, None, USER_AGENT)
            .ws("/v1/websocket/", "/v1/keepalive", &[], None)
            .await?;
        self.unidentified = Some(socket.clone());
        Ok(socket)
    }

    pub(crate) async fn sender(&mut self) -> Result<MessageSender<Store>> {
        let identified = self.identified_socket().await?;
        let unidentified = self.unidentified_socket().await?;
        let aci = self.store(Identity::Aci);
        let aci_key_pair = aci.get_identity_key_pair().await?;
        let pni_key_pair = self.store(Identity::Pni).get_identity_key_pair().await?;
        Ok(MessageSender::new(
            identified,
            unidentified,
            self.push_service.clone(),
            self.cipher(Identity::Aci)?,
            aci,
            self.account.aci(),
            self.account.pni(),
            aci_key_pair,
            Some(pni_key_pair),
            self.account.device_id()?,
        ))
    }

    pub fn own_service_id(&self) -> ServiceId {
        self.account.aci().into()
    }

    /// Tells Signal what this device can do, and tops up and rotates its keys.
    /// Run after linking and whenever the app is opened.
    pub async fn refresh_registration(&mut self) -> Result<()> {
        let identity = self.store(Identity::Aci).get_identity_key_pair().await?;
        let name = encrypt_device_name(
            &mut rand::rng(),
            &self.account.device_name,
            identity.identity_key(),
        )?;
        let mut manager = AccountManager::new(
            self.push_service.clone(),
            self.identified_socket().await?,
            Some(self.account.profile_key()),
        );
        manager
            .set_account_attributes(AccountAttributes {
                registration_id: self.account.registration_id,
                pni_registration_id: self.account.pni_registration_id,
                voice: false,
                video: false,
                fetches_messages: true,
                registration_lock: None,
                unidentified_access_key: Some(
                    self.account.profile_key().derive_access_key().to_vec(),
                ),
                unrestricted_unidentified_access: false,
                discoverable_by_phone_number: true,
                capabilities: Some(DeviceCapabilities {
                    storage: true,
                    transfer: false,
                    attachment_backfill: false,
                    spqr: true,
                    profiles_v2: false,
                    username_change_sync_message: true,
                }),
                name: Some(name),
                recovery_password: None,
            })
            .await?;
        manager
            .update_pre_key_bundle(&mut self.store(Identity::Aci), ServiceIdKind::Aci)
            .await?;
        manager
            .update_pre_key_bundle(&mut self.store(Identity::Pni), ServiceIdKind::Pni)
            .await?;
        Ok(())
    }

    /// Removes this device from the Signal account and erases its data.
    pub async fn unlink(mut self) -> Result<()> {
        let device = self.account.device_id()?;
        let removed = match self.identified_socket().await {
            Ok(mut socket) => socket.unlink_device(device).await.map_err(Into::into),
            Err(error) => Err(error),
        };
        // Erased also when Signal cannot be told (decision 009).
        self.db.erase()?;
        removed
    }
}
