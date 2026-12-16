// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

//! Real encrypted envelopes from a second libsignal party, without a network.

use std::{sync::Arc, time::SystemTime};

use libsignal_protocol::{
    GenericSignedPreKey, IdentityKeyPair, InMemSignalProtocolStore, PreKeyBundle, ProtocolAddress,
    message_encrypt, process_prekey_bundle,
};
use libsignal_service::{
    content::DataMessage,
    envelope::Envelope,
    pre_keys::{PreKeysStore, generate_signed_pre_keys},
    proto::{Content, content, envelope, sync_message},
};
use prost::Message;
use uuid::Uuid;

use crate::{
    account::Account,
    blocking,
    client::Client,
    db::{Db, DbKey},
    flim_data::{FlimData, MAX_SIZE},
    messages::{self, ChatId, MessageKind},
    protocol::{Identity, Store},
    receive::{Outcome, process},
};

/// A linked Flim device and someone writing to it.
struct Pair {
    directory: tempfile::TempDir,
    key: DbKey,
    client: Client,
    sender: InMemSignalProtocolStore,
    sender_address: ProtocolAddress,
    next_timestamp: u64,
}

async fn pair() -> Pair {
    let directory = tempfile::tempdir().unwrap();
    let key = DbKey::generate();
    let db = Db::open(&directory.path().join("flim.sqlite"), &key).unwrap();
    let mut rng = rand::rng();

    let account = Account {
        aci: Uuid::from_u128(1),
        pni: Uuid::from_u128(2),
        phone_number: "+358401234567".into(),
        password: "password".into(),
        device_id: 2,
        registration_id: 7,
        pni_registration_id: 8,
        profile_key: [3; 32],
        device_name: "Flim test".into(),
    };
    account.save(&db).unwrap();
    let identity = IdentityKeyPair::generate(&mut rng);
    let mut store = Store::new(db.clone(), Identity::Aci);
    store.set_identity_key_pair(&identity).unwrap();
    store.set_registration_id(7).unwrap();
    let (signed, kyber) = generate_signed_pre_keys(&mut store, &mut rng, &identity)
        .await
        .unwrap();
    store
        .store_signed_pre_key_bundle(&signed, &kyber)
        .await
        .unwrap();

    let mut sender = InMemSignalProtocolStore::new(IdentityKeyPair::generate(&mut rng), 9).unwrap();
    let sender_address =
        ProtocolAddress::new(Uuid::from_u128(3).to_string(), 1.try_into().unwrap());
    let bundle = PreKeyBundle::new(
        7,
        account.device_id().unwrap(),
        None,
        signed.id().unwrap(),
        signed.public_key().unwrap(),
        signed.signature().unwrap(),
        kyber.id().unwrap(),
        kyber.public_key().unwrap(),
        kyber.signature().unwrap(),
        *identity.identity_key(),
    )
    .unwrap();
    process_prekey_bundle(
        &account.address().unwrap(),
        &sender_address,
        &mut sender.session_store,
        &mut sender.identity_store,
        &bundle,
        SystemTime::now(),
        &mut rng,
    )
    .await
    .unwrap();

    Pair {
        directory,
        key,
        client: Client::open(db).unwrap(),
        sender,
        sender_address,
        next_timestamp: 1_000,
    }
}

impl Pair {
    fn db(&self) -> &Arc<Db> {
        &self.client.db
    }

    fn sender_id(&self) -> libsignal_protocol::ServiceId {
        libsignal_protocol::ServiceId::parse_from_service_id_string(self.sender_address.name())
            .unwrap()
    }

    fn chat(&self) -> ChatId {
        ChatId::Contact(self.sender_id())
    }

    async fn envelope(&mut self, body: content::Content) -> Envelope {
        let mut plaintext = Content {
            content: Some(body),
            ..Content::default()
        }
        .encode_to_vec();
        plaintext.push(0x80);
        plaintext.resize(plaintext.len().next_multiple_of(160), 0);
        let account = &self.client.account;
        let ciphertext = message_encrypt(
            &plaintext,
            &account.address().unwrap(),
            &self.sender_address,
            &mut self.sender.session_store,
            &mut self.sender.identity_store,
            SystemTime::now(),
            &mut rand::rng(),
        )
        .await
        .unwrap();
        self.next_timestamp += 1;
        Envelope {
            // Every message is a pre-key message until the other side answers.
            r#type: Some(envelope::Type::PrekeyMessage.into()),
            source_service_id: Some(self.sender_address.name().to_owned()),
            source_device_id: Some(1),
            destination_service_id: Some(account.aci.to_string()),
            client_timestamp: Some(self.next_timestamp),
            server_timestamp: Some(self.next_timestamp),
            content: Some(ciphertext.serialize().to_vec()),
            ..Envelope::default()
        }
    }

    async fn text(&mut self, body: &str, flim: Option<FlimData>) -> Envelope {
        let message = DataMessage {
            body: Some(body.to_owned()),
            timestamp: Some(self.next_timestamp + 1),
            flim_data: flim.map(|data| data.encode_to_vec()),
            ..DataMessage::default()
        };
        self.envelope(content::Content::DataMessage(message)).await
    }

    async fn receive(&mut self, envelope: Envelope) -> crate::Result<Outcome> {
        process(&mut self.client, envelope).await
    }

    fn bodies(&self) -> Vec<String> {
        messages::recent(self.db(), 10)
            .unwrap()
            .into_iter()
            .map(|message| message.body)
            .collect()
    }
}

#[tokio::test]
async fn d002_a_message_is_stored_and_seen_only_once() {
    let mut pair = pair().await;
    let envelope = pair.text("hello", None).await;

    let first = pair.receive(envelope.clone()).await.unwrap();
    assert!(matches!(first, Outcome::NewMessage(m) if m.body == "hello"));
    let second = pair.receive(envelope).await.unwrap();
    assert!(!matches!(second, Outcome::NewMessage(_)));
    assert_eq!(pair.bodies(), ["hello"]);
}

#[tokio::test]
async fn d002_a_message_that_cannot_be_stored_can_be_received_again() {
    let mut pair = pair().await;
    let envelope = pair.text("kept", None).await;
    pair.db()
        .run(|c| {
            c.execute_batch(
                "CREATE TRIGGER full BEFORE INSERT ON messages
                 BEGIN SELECT RAISE(ABORT, 'disk full'); END",
            )
        })
        .unwrap();

    // An error means the envelope is not acknowledged.
    assert!(pair.receive(envelope.clone()).await.is_err());
    pair.db()
        .run(|c| c.execute_batch("DROP TRIGGER full"))
        .unwrap();

    // Decrypting again only works if the key state was rolled back too.
    let outcome = pair.receive(envelope).await.unwrap();
    assert!(matches!(outcome, Outcome::NewMessage(m) if m.body == "kept"));
}

#[tokio::test]
async fn d002_an_unreadable_envelope_stores_nothing() {
    let mut pair = pair().await;
    let mut envelope = pair.text("lost", None).await;
    if let Some(content) = envelope.content.as_mut() {
        let last = content.len() - 1;
        content[last] ^= 1;
    }
    assert!(matches!(
        pair.receive(envelope).await,
        Ok(Outcome::Unreadable)
    ));
    assert!(pair.bodies().is_empty());
}

#[tokio::test]
async fn d009_the_database_is_encrypted_and_opens_only_with_its_key() {
    let mut pair = pair().await;
    let envelope = pair.text("a very secret sentence", None).await;
    pair.receive(envelope).await.unwrap();

    for file in std::fs::read_dir(pair.directory.path()).unwrap() {
        let bytes = std::fs::read(file.unwrap().path()).unwrap();
        assert!(!bytes.windows(11).any(|w| w == b"very secret"));
    }
    let path = pair.directory.path().join("flim.sqlite");
    assert!(Db::open(&path, &DbKey::generate()).is_err());
    assert!(Db::open(&path, &pair.key).is_ok());
}

#[tokio::test]
async fn d009_erasing_leaves_no_account_or_messages() {
    let mut pair = pair().await;
    let envelope = pair.text("gone", None).await;
    pair.receive(envelope).await.unwrap();
    pair.db().erase().unwrap();
    assert!(Account::load(pair.db()).unwrap().is_none());
    assert!(pair.bodies().is_empty());
}

#[tokio::test]
async fn d015_a_blocked_sender_is_not_stored() {
    let mut pair = pair().await;
    let blocked = sync_message::Blocked {
        acis: vec![pair.sender_id().service_id_string()],
        ..Default::default()
    };
    blocking::replace(pair.db(), &blocked).unwrap();
    let envelope = pair.text("unwanted", None).await;
    assert!(matches!(pair.receive(envelope).await, Ok(Outcome::Nothing)));
    assert!(pair.bodies().is_empty());
}

#[tokio::test]
async fn d015_the_list_is_not_replaced_before_it_has_arrived() {
    let mut pair = pair().await;
    let chat = pair.chat();
    let refused = blocking::set_in_list(&mut pair.client, &chat, true).await;
    assert!(matches!(refused, Err(crate::Error::BlockedListUnknown)));
}

#[tokio::test]
async fn d021_a_hidden_message_shows_nothing_and_marks_a_flim_user() {
    let mut pair = pair().await;
    let message = DataMessage {
        flim_data: Some(FlimData::new().encode_to_vec()),
        timestamp: Some(1_001),
        ..DataMessage::default()
    };
    let envelope = pair.envelope(content::Content::DataMessage(message)).await;

    assert!(matches!(pair.receive(envelope).await, Ok(Outcome::Nothing)));
    assert!(pair.bodies().is_empty());
    assert!(
        messages::flim_user_seen(pair.db(), &pair.sender_id())
            .unwrap()
            .is_some()
    );
}

#[tokio::test]
async fn d021_a_visible_message_with_the_field_is_an_ordinary_message() {
    let mut pair = pair().await;
    let envelope = pair.text("visible", Some(FlimData::new())).await;
    let outcome = pair.receive(envelope).await.unwrap();
    assert!(matches!(outcome, Outcome::NewMessage(m) if m.kind == MessageKind::Text));
}

#[test]
fn d021_newer_parts_are_skipped_and_wrong_fields_ignored() {
    let mut newer = FlimData::new();
    newer.version = 9;
    let mut bytes = newer.encode_to_vec();
    prost::encoding::bytes::encode(100, &b"a later part".to_vec(), &mut bytes);
    assert_eq!(FlimData::read(&bytes).unwrap().version, 9);

    prost::encoding::bytes::encode(101, &vec![0_u8; MAX_SIZE], &mut bytes);
    assert!(FlimData::read(&bytes).is_none());
    assert!(FlimData::read(b"not protobuf \xff\xff").is_none());
    assert!(FlimData::read(b"").is_none());
}

#[test]
fn d008_signal_refusing_an_old_reply_is_reported_as_link_expired() {
    use crate::Error;
    use libsignal_service::{provisioning::ProvisioningError, push_service::ServiceError};

    let refused = ProvisioningError::ServiceError(ServiceError::InvalidDeviceVerificationCode);
    assert!(matches!(Error::from(refused), Error::LinkExpired));
    let other = ProvisioningError::MissingMessage;
    assert!(matches!(Error::from(other), Error::Provisioning(_)));
}
