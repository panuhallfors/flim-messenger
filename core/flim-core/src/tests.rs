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

    fn bodies_all(&self) -> Vec<String> {
        messages::recent(self.db(), 1000)
            .unwrap()
            .into_iter()
            .map(|message| message.body)
            .collect()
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
    let full =
        ProvisioningError::ServiceError(ServiceError::DeviceLimitReached { current: 5, max: 5 });
    assert!(matches!(Error::from(full), Error::TooManyDevices));
}

/// A helper that answers like the real one: it takes the key, then has no reply
/// at first, and then the reply. With `ended`, it has forgotten the session.
/// What it was given is in the second value.
async fn fake_helper(
    ended: bool,
) -> (
    String,
    std::sync::Arc<std::sync::Mutex<Option<serde_json::Value>>>,
) {
    use std::sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    };
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::TcpListener,
    };

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    let given: Arc<Mutex<Option<serde_json::Value>>> = Arc::default();
    let kept = given.clone();
    tokio::spawn(async move {
        let replies = AtomicUsize::new(0);
        loop {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut buffer = vec![0_u8; 4096];
            let read = stream.read(&mut buffer).await.unwrap();
            let request = String::from_utf8_lossy(&buffer[..read]).into_owned();
            let lower = request.to_lowercase();
            let (status, body): (&str, &[u8]) = if ended {
                ("404 Not Found", b"")
            } else if lower.starts_with("put /v1/sessions/") && lower.contains("/key ") {
                let json = request.split("\r\n\r\n").nth(1).unwrap_or_default();
                *kept.lock().unwrap() = serde_json::from_str(json).ok();
                ("204 No Content", b"")
            } else {
                let pickup = kept
                    .lock()
                    .unwrap()
                    .as_ref()
                    .and_then(|v| v["pickup_token"].as_str().map(str::to_lowercase));
                if pickup.is_none_or(|token| !lower.contains(&format!("bearer {token}"))) {
                    ("404 Not Found", b"")
                } else if replies.fetch_add(1, Ordering::SeqCst) == 0 {
                    ("204 No Content", b"")
                } else {
                    ("200 OK", &[1, 2, 3])
                }
            };
            let head = format!(
                "HTTP/1.1 {status}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
                body.len()
            );
            stream.write_all(head.as_bytes()).await.unwrap();
            stream.write_all(body).await.unwrap();
        }
    });
    (address, given)
}

const PAIRING: &str =
    "flim-link:6f1c1c3e-3f5a-4a5e-9a6b-1f2e3d4c5b6a:AQIDBAUGBwgJCgsMDQ4PEBESExQVFhcYGRobHB0eHyA";

#[tokio::test]
async fn d008_the_helper_client_gives_its_key_sealed_for_the_page_and_returns_the_reply() {
    use crate::link::{LinkingKey, PairingCode, helper_reply};
    use aes_gcm::{
        Aes256Gcm, KeyInit,
        aead::{Aead, Payload},
    };
    use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};

    let (helper, given) = fake_helper(false).await;
    let key = LinkingKey::generate();
    let pairing = PairingCode::parse(PAIRING).unwrap();
    let reply = helper_reply(&helper, &pairing, &key).await.unwrap();
    assert_eq!(reply, [1, 2, 3]);

    // What the helper was given is sealed: only the page, which has the secret,
    // can open it, and only for this session.
    let given = given.lock().unwrap().clone().unwrap();
    let sealed = URL_SAFE_NO_PAD
        .decode(given["key"].as_str().unwrap())
        .unwrap();
    let secret: Vec<u8> = (1..=32).collect();
    let session = uuid::Uuid::parse_str("6f1c1c3e-3f5a-4a5e-9a6b-1f2e3d4c5b6a").unwrap();
    let cipher = Aes256Gcm::new_from_slice(&secret).unwrap();
    let (nonce, rest) = sealed.split_at(12);
    let nonce: [u8; 12] = nonce.try_into().unwrap();
    let opened = cipher
        .decrypt(
            (&nonce).into(),
            Payload {
                msg: rest,
                aad: session.as_bytes(),
            },
        )
        .unwrap();
    assert_eq!(opened.len(), 33);
    assert_eq!(opened[0], 5);
    assert!(key.url("x").contains("pub_key="));
    assert!(
        cipher
            .decrypt(
                (&nonce).into(),
                Payload {
                    msg: rest,
                    aad: b"another session"
                }
            )
            .is_err()
    );
    // The helper is not given the secret.
    assert!(!given.to_string().contains("AQIDBAUGBwgJ"));
}

#[tokio::test]
async fn d008_a_session_the_helper_has_forgotten_is_reported_as_link_expired() {
    use crate::{
        Error,
        link::{LinkingKey, PairingCode, helper_reply},
    };

    let (helper, _) = fake_helper(true).await;
    let pairing = PairingCode::parse(PAIRING).unwrap();
    let result = helper_reply(&helper, &pairing, &LinkingKey::generate()).await;
    assert!(matches!(result, Err(Error::LinkExpired)));
}

#[test]
fn d008_a_pairing_code_is_read_as_the_page_writes_it_and_others_are_refused() {
    use crate::link::PairingCode;

    assert_eq!(PairingCode::parse(PAIRING).unwrap().text(), PAIRING);
    for bad in [
        "",
        "sgnl://linkdevice?uuid=a&pub_key=b",
        "flim-link:not-a-uuid:AQID",
        "flim-link:6f1c1c3e-3f5a-4a5e-9a6b-1f2e3d4c5b6a:AQID",
        "flim-link:6f1c1c3e-3f5a-4a5e-9a6b-1f2e3d4c5b6a",
    ] {
        assert!(PairingCode::parse(bad).is_err(), "{bad}");
    }
}

mod fake_signal;

mod updates;

mod automatic;
mod briefs;
mod calls;
mod chats;
mod conversation;
mod deletion;
mod doorbell;
mod group_edit;
mod groups;
mod listen;
mod local_data;
mod logging;
mod media;
mod notify;
mod safety;
mod settings;
mod shared;
mod storage;

/// The orientation a JPEG names, for the tests of what was kept.
fn media_orientation(bytes: &[u8]) -> Option<u16> {
    let at = bytes.windows(6).position(|window| window == b"Exif\0\0")?;
    let tiff = &bytes[at + 6..];
    // Written by the core: big endian, one entry, value at offset 18 of the TIFF part.
    (tiff.get(..2)? == b"MM").then(|| u16::from_be_bytes([tiff[18], tiff[19]]))
}

#[test]
fn d012_the_apps_can_read_a_quiet_line() {
    use crate::{calls::CallKind, conversation::ChatEvent, ffi::chat_event};

    assert_eq!(
        chat_event("timer:3600".into()),
        Some(ChatEvent::TimerChanged { seconds: 3600 })
    );
    assert_eq!(chat_event("pinned".into()), Some(ChatEvent::Pinned));
    assert_eq!(
        chat_event("safety".into()),
        Some(ChatEvent::SafetyNumberChanged)
    );
    let call = ChatEvent::Call {
        call: crate::calls::CallLine {
            kind: CallKind::Voice,
            outgoing: false,
            outcome: crate::calls::CallOutcome::Missed,
            who: None,
        },
    };
    assert_eq!(chat_event(call.to_text()), Some(call));
    assert_eq!(chat_event("something new".into()), None);
}

#[test]
fn d026_the_phone_gets_the_same_prompt_and_reads_the_same_answer() {
    use crate::{
        briefs::BriefContext,
        ffi::{brief_read_answer, brief_system_message, brief_user_message},
    };

    assert!(brief_system_message().contains("title"));
    let message = brief_user_message(
        "Hello there".into(),
        vec![BriefContext {
            reply_target: true,
            sender: "Anni".into(),
            text: "Coming?".into(),
        }],
    );
    assert_eq!(
        message,
        "Transcript:\nHello there\n\nChat context:\nReply target: yes\nSender: Anni\nText: Coming?\n\n"
    );
    let answer =
        brief_read_answer("```json\n{\"title\":\"Hi\",\"summary\":\"Hello.\"}\n```".into())
            .expect("a title and a summary");
    assert_eq!(
        (answer.title.as_str(), answer.summary.as_str()),
        ("Hi", "Hello.")
    );
    assert!(brief_read_answer("not json".into()).is_none());
}

#[test]
fn d008_the_account_of_a_linking_reply_is_read_from_its_bytes_or_its_text() {
    use libsignal_service::provisioning::ProvisionMessage;

    use crate::link::reply_account;

    let account = uuid::Uuid::from_u128(0x0123_4567_89ab_cdef_0123_4567_89ab_cdef);
    let bytes = ProvisionMessage {
        aci_binary: Some(account.as_bytes().to_vec()),
        ..Default::default()
    };
    let text = ProvisionMessage {
        aci: Some(account.to_string()),
        ..Default::default()
    };
    assert_eq!(reply_account(&bytes), Some(account));
    assert_eq!(reply_account(&text), Some(account));
    assert_eq!(reply_account(&ProvisionMessage::default()), None);
}
