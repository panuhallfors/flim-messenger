// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

//! Linking to a Signal account (decision 008).

use std::{sync::Arc, time::Duration};

use base64::{Engine, engine::general_purpose::STANDARD};
use futures::{StreamExt, channel::mpsc};
use libsignal_protocol::{IdentityKeyPair, KeyPair};
use libsignal_service::{
    configuration::SignalServers,
    provisioning::{
        NewDeviceRegistration, ProvisionEnvelope, ProvisioningCipher, ProvisioningError,
        SecondaryDeviceProvisioning, finish_link, link_device,
    },
    push_service::PushService,
};
use prost::Message;
use rand::distr::{Alphanumeric, SampleString};
use reqwest::StatusCode;
use serde::Deserialize;

use crate::{
    Error, Result, USER_AGENT,
    account::Account,
    db::Db,
    protocol::{Identity, Store},
};

fn push_service() -> PushService {
    PushService::new(SignalServers::Production, None, USER_AGENT)
}

fn password() -> String {
    Alphanumeric.sample_string(&mut rand::rng(), 24)
}

/// Clears what an abandoned attempt left, and refuses if already linked.
fn prepare(db: &Db) -> Result<()> {
    if Account::load(db)?.is_some() {
        return Err(Error::AlreadyLinked);
    }
    db.erase()
}

fn stores(db: &Arc<Db>) -> (Store, Store) {
    (
        Store::new(db.clone(), Identity::Aci),
        Store::new(db.clone(), Identity::Pni),
    )
}

fn save(
    db: &Arc<Db>,
    password: String,
    device_name: &str,
    new: NewDeviceRegistration,
) -> Result<Account> {
    let (aci, pni) = stores(db);
    let account = Account {
        aci: new.service_ids.aci,
        pni: new.service_ids.pni,
        phone_number: new.phone_number.to_string(),
        password,
        device_id: new.device_id.into(),
        registration_id: new.registration_id,
        pni_registration_id: new.pni_registration_id,
        profile_key: new.profile_key.get_bytes(),
        device_name: device_name.to_owned(),
    };
    let transaction = db.transaction()?;
    aci.set_identity_key_pair(&IdentityKeyPair::new(
        new.aci_public_key,
        new.aci_private_key,
    ))?;
    pni.set_identity_key_pair(&IdentityKeyPair::new(
        new.pni_public_key,
        new.pni_private_key,
    ))?;
    aci.set_registration_id(account.registration_id)?;
    pni.set_registration_id(account.pni_registration_id)?;
    if let Some(entropy_pool) = &new.account_entropy_pool {
        db.set("account_entropy_pool", entropy_pool.to_string().as_bytes())?;
    }
    account.save(db)?;
    transaction.commit()?;
    Ok(account)
}

/// Links while Flim holds the connection and shows the code itself, for Signal
/// on another phone. Signal closes the connection after 90 seconds.
pub async fn link_direct(
    db: Arc<Db>,
    device_name: &str,
    on_url: impl FnOnce(String),
) -> Result<Account> {
    prepare(&db)?;
    let password = password();
    let (mut aci, mut pni) = stores(&db);
    let mut rng = rand::rng();
    let (sender, mut receiver) = mpsc::channel(1);

    let linking = link_device(
        &mut aci,
        &mut pni,
        &mut rng,
        push_service(),
        &password,
        device_name,
        sender,
    );
    let listening = async {
        let Some(SecondaryDeviceProvisioning::Url(url)) = receiver.next().await else {
            return None;
        };
        on_url(url.to_string());
        match receiver.next().await {
            Some(SecondaryDeviceProvisioning::NewDeviceRegistration(new)) => Some(new),
            _ => None,
        }
    };
    let (linked, new) = futures::join!(linking, listening);
    linked?;
    let new = new.ok_or(ProvisioningError::MissingMessage)?;
    save(&db, password, device_name, new)
}

/// A linking key for a connection that someone else holds: the link helper.
pub struct LinkingKey(ProvisioningCipher, KeyPair);

impl LinkingKey {
    pub fn generate() -> Self {
        let key_pair = KeyPair::generate(&mut rand::rng());
        Self(ProvisioningCipher::from_key_pair(key_pair), key_pair)
    }

    /// The text of the code that Signal scans.
    pub fn url(&self, address: &str) -> String {
        let mut url = url::Url::parse("sgnl://linkdevice").expect("valid URL");
        url.query_pairs_mut()
            .append_pair("uuid", address)
            .append_pair("pub_key", &STANDARD.encode(self.1.public_key.serialize()));
        url.to_string()
    }

    /// Finishes linking with Signal's encrypted reply.
    pub async fn finish(&self, db: Arc<Db>, reply: &[u8], device_name: &str) -> Result<Account> {
        prepare(&db)?;
        let envelope =
            ProvisionEnvelope::decode(reply).map_err(|_| Error::Invalid("linking reply"))?;
        let message = self.0.decrypt(envelope)?;
        let password = password();
        let (mut aci, mut pni) = stores(&db);
        let new = finish_link(
            &mut aci,
            &mut pni,
            &mut rand::rng(),
            push_service(),
            &password,
            device_name,
            message,
        )
        .await?;
        save(&db, password, device_name, new)
    }
}

#[derive(Deserialize)]
struct HelperSession {
    session: String,
    token: String,
}

/// One request to the helper: its answer, or `None` when it has nothing yet.
async fn helper_get(client: &reqwest::Client, url: String, token: &str) -> Result<Option<Vec<u8>>> {
    let response = client.get(url).bearer_auth(token).send().await?;
    match response.status() {
        StatusCode::OK => Ok(Some(response.bytes().await?.to_vec())),
        StatusCode::NO_CONTENT => Ok(None),
        // The session ended before the reply was picked up.
        StatusCode::NOT_FOUND => Err(Error::LinkExpired),
        status => Err(Error::Helper(status.as_u16())),
    }
}

/// Opens a session with the link helper, passes on each code to show (the
/// helper renews the address, so the code changes), and returns Signal's
/// encrypted reply once the helper has it. Finish with [`LinkingKey::finish`].
pub async fn helper_reply(
    helper: &str,
    key: &LinkingKey,
    show: impl Fn(String),
) -> Result<Vec<u8>> {
    let client = reqwest::Client::new();
    let created = client.post(format!("{helper}/v1/sessions")).send().await?;
    if !created.status().is_success() {
        return Err(Error::Helper(created.status().as_u16()));
    }
    let session: HelperSession = serde_json::from_slice(&created.bytes().await?)?;
    let base = format!("{helper}/v1/sessions/{}", session.session);
    let mut shown = String::new();
    loop {
        if let Some(reply) = helper_get(&client, format!("{base}/reply"), &session.token).await? {
            return Ok(reply);
        }
        if let Some(address) =
            helper_get(&client, format!("{base}/address"), &session.token).await?
        {
            let address = String::from_utf8_lossy(&address).into_owned();
            if address != shown {
                show(key.url(&address));
                shown = address;
            }
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
}
