// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

//! Linking to a Signal account (decision 008).

use std::{sync::Arc, time::Duration};

use base64::{
    Engine,
    engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD},
};
use futures::StreamExt;
use libsignal_protocol::{IdentityKeyPair, KeyPair, ServiceId};
use libsignal_service::{
    configuration::SignalServers,
    provisioning::{
        NewDeviceRegistration, ProvisionEnvelope, ProvisionMessage, ProvisioningCipher,
        ProvisioningError, ProvisioningPipe, ProvisioningStep, finish_link,
    },
    push_service::PushService,
};
use prost::Message;
use rand::distr::{Alphanumeric, SampleString};
use reqwest::StatusCode;
use uuid::Uuid;

use crate::{
    Error, Result, USER_AGENT,
    account::{self, Account},
    db::Db,
    messages,
    protocol::{Identity, Store},
};

fn push_service() -> PushService {
    PushService::new(SignalServers::Production, None, USER_AGENT)
}

fn password() -> String {
    Alphanumeric.sample_string(&mut rand::rng(), 24)
}

/// Refuses early if this device is linked and in use.
fn refuse_if_linked(db: &Db) -> Result<()> {
    if Account::load(db)?.is_some() && !account::is_unlinked(db)? {
        return Err(Error::AlreadyLinked);
    }
    Ok(())
}

/// Decides what happens to what is stored, before the device registers with
/// Signal (decision 009):
/// - nothing stored, or what an abandoned attempt left: erased;
/// - a device that Signal removed, linking to the **same** account: the chats
///   stay, and the keys of the old device go;
/// - the same, to a **different** account: after `confirm`, everything is
///   erased first; without it, nothing changes.
fn prepare(db: &Db, new_account: Uuid, confirm: impl FnOnce() -> bool) -> Result<()> {
    refuse_if_linked(db)?;
    match Account::load(db)? {
        None => db.erase(),
        Some(old) if old.aci == new_account => db.erase_protocol(),
        Some(_) if confirm() => db.erase(),
        Some(_) => Err(Error::Declined),
    }
}

/// For tests: what linking decides before the device registers.
#[cfg(test)]
pub(crate) fn prepare_for_test(
    db: &Db,
    new_account: Uuid,
    confirm: impl FnOnce() -> bool,
) -> Result<()> {
    prepare(db, new_account, confirm)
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
        db.set(
            crate::storage::ENTROPY_POOL,
            entropy_pool.to_string().as_bytes(),
        )?;
    }
    account.save(db)?;
    account::clear_unlinked(db)?;
    crate::storage::start(db, messages::now())?;
    // After the first link the user's own chat is the latest one (decision 010).
    crate::chats::start_note_to_self(db, &ServiceId::from(account.aci()), messages::now())?;
    transaction.commit()?;
    Ok(account)
}

/// The account that the main device's reply is for. Signal's phone apps give it
/// as 16 bytes; the reply also has a field for it as text.
pub(crate) fn reply_account(message: &ProvisionMessage) -> Option<Uuid> {
    message
        .aci_binary
        .as_deref()
        .and_then(|aci| Uuid::from_slice(aci).ok())
        .or_else(|| Uuid::parse_str(message.aci.as_deref()?).ok())
}

/// Registers this device with Signal once the main device has answered, and
/// stores the account. `confirm` is asked only if that would replace the chats
/// of another account.
async fn register(
    db: &Arc<Db>,
    message: ProvisionMessage,
    device_name: &str,
    confirm: impl FnOnce() -> bool,
) -> Result<Account> {
    let account = reply_account(&message).ok_or(Error::Invalid("linking reply"))?;
    tracing::info!("linking reply received");
    prepare(db, account, confirm)?;
    let password = password();
    let (mut aci, mut pni) = stores(db);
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
    tracing::info!("registered as a linked device");
    save(db, password, device_name, new)
}

/// Links while Flim holds the connection and shows the code itself, for Signal
/// on another phone. Signal closes the connection after 90 seconds.
pub async fn link_direct(
    db: Arc<Db>,
    device_name: &str,
    on_url: impl FnOnce(String),
    on_answer: impl FnOnce(),
    confirm: impl FnOnce() -> bool,
) -> Result<Account> {
    refuse_if_linked(&db)?;
    let socket = push_service()
        .ws(
            "/v1/websocket/provisioning/",
            "/v1/keepalive/provisioning",
            &[],
            None,
        )
        .await?;
    let steps = ProvisioningPipe::from_socket(socket, &mut rand::rng()).stream();
    futures::pin_mut!(steps);
    let Some(ProvisioningStep::Url(url)) = steps.next().await.transpose()? else {
        return Err(ProvisioningError::MissingUrl.into());
    };
    on_url(url.to_string());
    let Some(ProvisioningStep::Message(message)) = steps.next().await.transpose()? else {
        return Err(ProvisioningError::MissingMessage.into());
    };
    on_answer();
    register(&db, message, device_name, confirm).await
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
    pub async fn finish(
        &self,
        db: Arc<Db>,
        reply: &[u8],
        device_name: &str,
        confirm: impl FnOnce() -> bool,
    ) -> Result<Account> {
        refuse_if_linked(&db)?;
        let envelope =
            ProvisionEnvelope::decode(reply).map_err(|_| Error::Invalid("linking reply"))?;
        let message = self.0.decrypt(envelope)?;
        register(&db, message, device_name, confirm).await
    }
}

/// What the page on another screen shows as a code for Flim to scan: the
/// session at the helper and a secret that only the page and Flim know
/// (decision 008). The helper never sees the secret.
#[derive(Clone, PartialEq, Eq)]
pub struct PairingCode {
    session: Uuid,
    secret: [u8; 32],
}

const PAIRING_PREFIX: &str = "flim-link:";

impl PairingCode {
    pub fn parse(text: &str) -> Result<Self> {
        let bad = Error::Invalid("pairing code");
        let rest = text
            .trim()
            .strip_prefix(PAIRING_PREFIX)
            .ok_or(Error::Invalid("pairing code"))?;
        let (session, secret) = rest.split_once(':').ok_or(Error::Invalid("pairing code"))?;
        let secret: [u8; 32] = URL_SAFE_NO_PAD
            .decode(secret)
            .ok()
            .and_then(|bytes| bytes.try_into().ok())
            .ok_or(bad)?;
        Ok(Self {
            session: session
                .parse()
                .map_err(|_| Error::Invalid("pairing code"))?,
            secret,
        })
    }

    /// The text of the code, as the page writes it.
    pub fn text(&self) -> String {
        format!(
            "{PAIRING_PREFIX}{}:{}",
            self.session,
            URL_SAFE_NO_PAD.encode(self.secret)
        )
    }

    /// Seals a message for the page: authenticated and encrypted with the
    /// secret, and bound to this session, so that the helper can neither read
    /// nor swap it. The nonce comes first.
    fn seal(&self, plaintext: &[u8]) -> Result<String> {
        use aes_gcm::{
            Aes256Gcm, KeyInit,
            aead::{Aead, Payload},
        };
        let nonce: [u8; 12] = rand::random();
        let cipher =
            Aes256Gcm::new_from_slice(&self.secret).map_err(|_| Error::Invalid("pairing code"))?;
        let sealed = cipher
            .encrypt(
                (&nonce).into(),
                Payload {
                    msg: plaintext,
                    aad: self.session.as_bytes(),
                },
            )
            .map_err(|_| Error::Invalid("pairing code"))?;
        Ok(URL_SAFE_NO_PAD.encode([nonce.as_slice(), &sealed].concat()))
    }
}

/// The helper ends a session after this at the latest.
const SESSION: Duration = Duration::from_secs(600);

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

/// Gives the page its public key through the helper, sealed with the pairing
/// secret, then waits for Signal's encrypted reply to be handed over, and
/// returns it. Finish with [`LinkingKey::finish`].
pub async fn helper_reply(
    helper: &str,
    pairing: &PairingCode,
    key: &LinkingKey,
) -> Result<Vec<u8>> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(30))
        .build()?;
    let base = format!("{helper}/v1/sessions/{}", pairing.session);
    let pickup = URL_SAFE_NO_PAD.encode(rand::random::<[u8; 32]>());
    let given = client
        .put(format!("{base}/key"))
        .json(&serde_json::json!({
            "key": pairing.seal(&key.1.public_key.serialize())?,
            "pickup_token": pickup,
        }))
        .send()
        .await?;
    match given.status() {
        status if status.is_success() => {}
        // The page's session is gone, or someone else has given a key to it.
        StatusCode::NOT_FOUND | StatusCode::CONFLICT => return Err(Error::LinkExpired),
        status => return Err(Error::Helper(status.as_u16())),
    }
    let started = std::time::Instant::now();
    loop {
        match helper_get(&client, format!("{base}/reply"), &pickup).await {
            Ok(Some(reply)) => return Ok(reply),
            Ok(None) => {}
            // While the user is in Signal the system may drop our connection.
            // The helper still has the reply when Flim is back.
            Err(Error::Network(_)) if started.elapsed() < SESSION => {}
            Err(error) => return Err(error),
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
}
