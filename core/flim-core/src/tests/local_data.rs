// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

//! Data on the phone (decision 009): disappearing messages, and a device that
//! Signal has removed.

use chrono::{TimeZone, Utc};
use libsignal_service::{
    content::{Content, ContentBody, DataMessage, Metadata, SyncMessage},
    proto::sync_message,
};

use super::{Pair, pair};
use crate::{
    account,
    ffi::{Core, LinkState},
    link, messages,
    receive::apply,
};

const MINUTE_MS: u64 = 60_000;

fn metadata(sender: libsignal_protocol::ServiceId, at: u64) -> Metadata {
    Metadata {
        sender,
        destination: sender,
        sender_device: 1.try_into().unwrap(),
        pni_verified: None,
        client_timestamp: Utc.timestamp_millis_opt(at as i64).unwrap(),
        server_timestamp: Utc.timestamp_millis_opt(at as i64).unwrap(),
        needs_receipt: false,
        unidentified_sender: true,
        was_plaintext: false,
        server_guid: None,
    }
}

impl Pair {
    pub(super) fn own(&self) -> libsignal_protocol::ServiceId {
        self.client.account.aci().into()
    }

    /// Applies a message from the other person that carries a timer.
    fn receive_with_timer(&self, body: &str, sent_at: u64, seconds: u32) {
        let message = DataMessage {
            body: Some(body.to_owned()),
            timestamp: Some(sent_at),
            expire_timer: Some(seconds),
            ..DataMessage::default()
        };
        let content = Content {
            metadata: metadata(self.sender_id(), sent_at),
            body: ContentBody::DataMessage(message),
        };
        apply(self.db(), &self.client.account, content).unwrap();
    }

    fn sync_from(&self, sender: libsignal_protocol::ServiceId, sync: SyncMessage) -> Content {
        Content {
            metadata: metadata(sender, 5_000),
            body: ContentBody::SynchronizeMessage(sync),
        }
    }

    fn read_sync(&self, of: &libsignal_protocol::ServiceId, sent_at: u64) -> SyncMessage {
        SyncMessage {
            read: vec![sync_message::Read {
                sender_aci: Some(of.service_id_string()),
                timestamp: Some(sent_at),
                ..sync_message::Read::default()
            }],
            ..SyncMessage::default()
        }
    }
}

#[tokio::test]
async fn d009_a_received_timer_starts_when_the_message_is_read_here() {
    let pair = pair().await;
    pair.receive_with_timer("secret", 1_000, 60);

    let stored = &messages::recent(pair.db(), 10).unwrap()[0];
    assert_eq!((stored.expires_in, stored.expire_start), (60, None));
    // Unread, it stays however long it waits.
    assert_eq!(messages::expire(pair.db(), 10_000 * MINUTE_MS).unwrap(), 0);
    assert_eq!(messages::next_expiry(pair.db()).unwrap(), None);

    messages::start_timers_through(pair.db(), &pair.chat(), 1_000, 100_000).unwrap();
    assert_eq!(messages::next_expiry(pair.db()).unwrap(), Some(160_000));
    assert_eq!(messages::expire(pair.db(), 159_999).unwrap(), 0);
    assert_eq!(messages::expire(pair.db(), 160_000).unwrap(), 1);
    assert!(pair.bodies_all().is_empty());
}

#[tokio::test]
async fn d009_reading_starts_only_the_timers_up_to_the_message_read() {
    let pair = pair().await;
    pair.receive_with_timer("old", 1_000, 60);
    pair.receive_with_timer("new", 2_000, 60);

    messages::start_timers_through(pair.db(), &pair.chat(), 1_000, 5_000).unwrap();
    assert_eq!(messages::expire(pair.db(), 5_000 + 60_000).unwrap(), 1);
    assert_eq!(pair.bodies_all(), ["new"]);
}

#[tokio::test]
async fn d009_a_message_read_on_another_device_starts_its_timer() {
    let pair = pair().await;
    pair.receive_with_timer("secret", 1_000, 30);

    let sync = pair.read_sync(&pair.sender_id(), 1_000);
    let content = pair.sync_from(pair.own(), sync);
    apply(pair.db(), &pair.client.account, content).unwrap();
    let stored = &messages::recent(pair.db(), 10).unwrap()[0];
    assert!(stored.expire_start.is_some());
}

#[tokio::test]
async fn d009_only_the_users_own_devices_can_say_a_message_was_read() {
    let pair = pair().await;
    pair.receive_with_timer("secret", 1_000, 30);

    let sync = pair.read_sync(&pair.sender_id(), 1_000);
    let content = pair.sync_from(pair.sender_id(), sync);
    apply(pair.db(), &pair.client.account, content).unwrap();
    let stored = &messages::recent(pair.db(), 10).unwrap()[0];
    assert_eq!(stored.expire_start, None);
}

#[tokio::test]
async fn d009_a_message_the_user_sent_elsewhere_runs_from_when_it_was_sent() {
    let pair = pair().await;
    let message = DataMessage {
        body: Some("mine".into()),
        timestamp: Some(7_000),
        expire_timer: Some(10),
        ..DataMessage::default()
    };
    let sent = sync_message::Sent {
        destination_service_id: Some(pair.sender_id().service_id_string()),
        message: Some(message),
        ..sync_message::Sent::default()
    };
    let sync = SyncMessage {
        content: Some(sync_message::Content::Sent(sent)),
        ..SyncMessage::default()
    };
    let content = pair.sync_from(pair.own(), sync);
    apply(pair.db(), &pair.client.account, content).unwrap();

    assert_eq!(messages::next_expiry(pair.db()).unwrap(), Some(17_000));
}

#[tokio::test]
async fn d009_what_expired_while_flim_was_closed_is_gone_before_anything_is_shown() {
    let pair = pair().await;
    let long_ago = messages::now() - 10 * MINUTE_MS;
    pair.receive_with_timer("gone", long_ago, 60);
    pair.receive_with_timer("stays", long_ago + 1, 0);
    messages::start_timers_through(pair.db(), &pair.chat(), long_ago, long_ago).unwrap();

    // The app opens the core again, as when it is started.
    let core = Core::new(
        pair.directory.path().to_str().unwrap().to_owned(),
        pair.key.as_bytes().to_vec(),
    )
    .unwrap();
    let shown: Vec<_> = core
        .recent_messages(10)
        .unwrap()
        .into_iter()
        .map(|message| message.body)
        .collect();
    assert_eq!(shown, ["stays"]);
}

#[tokio::test]
async fn d009_a_device_signal_removed_keeps_its_chats_and_can_be_erased() {
    let pair = pair().await;
    pair.receive_with_timer("kept", 1_000, 0);
    let core = Core::new(
        pair.directory.path().to_str().unwrap().to_owned(),
        pair.key.as_bytes().to_vec(),
    )
    .unwrap();
    assert_eq!(core.link_state().unwrap(), LinkState::Linked);

    account::mark_unlinked(pair.db()).unwrap();
    assert_eq!(core.link_state().unwrap(), LinkState::Unlinked);
    // Readable, but nothing goes to Signal.
    assert_eq!(core.recent_messages(10).unwrap().len(), 1);
    assert!(matches!(
        crate::client::Client::open(pair.db().clone()),
        Err(crate::Error::Unlinked)
    ));

    let files = pair.directory.path().join("files");
    std::fs::create_dir_all(&files).unwrap();
    let erasing = core.clone();
    tokio::task::spawn_blocking(move || erasing.delete_everything())
        .await
        .unwrap()
        .unwrap();
    assert!(!files.exists());
    assert_eq!(core.link_state().unwrap(), LinkState::NotLinked);
    assert!(core.recent_messages(10).unwrap().is_empty());
}

#[tokio::test]
async fn d009_linking_again_to_the_same_account_keeps_the_chats() {
    let pair = pair().await;
    pair.receive_with_timer("kept", 1_000, 0);
    account::mark_unlinked(pair.db()).unwrap();

    let old = pair.client.account.aci;
    link::prepare_for_test(pair.db(), old, || {
        panic!("no question for the same account")
    })
    .unwrap();

    assert_eq!(pair.bodies_all(), ["kept"]);
    assert!(account::Account::load(pair.db()).unwrap().is_some());
    // The keys of the old device are gone.
    let sessions: i64 = pair
        .db()
        .run(|c| c.query_row("SELECT COUNT(*) FROM signed_pre_keys", [], |row| row.get(0)))
        .unwrap();
    assert_eq!(sessions, 0);
}

#[tokio::test]
async fn d009_linking_to_another_account_asks_first_and_erases_only_if_agreed() {
    let pair = pair().await;
    pair.receive_with_timer("old account", 1_000, 0);
    account::mark_unlinked(pair.db()).unwrap();
    let other = uuid::Uuid::from_u128(99);

    let declined = link::prepare_for_test(pair.db(), other, || false);
    assert!(matches!(declined, Err(crate::Error::Declined)));
    assert_eq!(
        pair.bodies_all(),
        ["old account"],
        "declining changes nothing"
    );

    link::prepare_for_test(pair.db(), other, || true).unwrap();
    assert!(pair.bodies_all().is_empty());
    assert!(account::Account::load(pair.db()).unwrap().is_none());
}

#[tokio::test]
async fn d009_a_device_still_in_use_cannot_be_linked_again() {
    let pair = pair().await;
    let result = link::prepare_for_test(pair.db(), uuid::Uuid::from_u128(1), || true);
    assert!(matches!(result, Err(crate::Error::AlreadyLinked)));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn d009_a_refusal_that_means_unlinked_is_remembered_and_nothing_else_is() {
    use fake_signal::{Event, FakeSignal};

    let server = FakeSignal::start().await;
    let pair = pair().await;
    pair.receive_with_timer("kept", 1_000, 0);
    let core = Core::new(
        pair.directory.path().to_str().unwrap().to_owned(),
        pair.key.as_bytes().to_vec(),
    )
    .unwrap();
    *core.test_server.lock().unwrap() = Some((server.url(), server.certificate_authority()));
    let fetch = || {
        let core = core.clone();
        async move {
            tokio::task::spawn_blocking(move || core.fetch(true, 5, 0))
                .await
                .unwrap()
        }
    };

    // A version Signal no longer accepts, or a fault on its side: not unlinked.
    for status in [499, 503] {
        server.refuse_with(Some(status));
        assert!(fetch().await.is_err());
        assert_eq!(
            core.link_state().unwrap(),
            LinkState::Linked,
            "status {status}"
        );
    }

    // Signal no longer knows this device.
    server.refuse_with(Some(401));
    assert!(fetch().await.is_err());
    assert_eq!(core.link_state().unwrap(), LinkState::Unlinked);

    // From then on it does not even try, and the chats can still be read.
    let refused_before = server
        .events()
        .iter()
        .filter(|e| matches!(e, Event::Refused(_)))
        .count();
    assert!(matches!(fetch().await, Err(crate::Error::Unlinked)));
    let refused_after = server
        .events()
        .iter()
        .filter(|e| matches!(e, Event::Refused(_)))
        .count();
    assert_eq!(refused_before, refused_after);
    assert_eq!(core.recent_messages(10).unwrap().len(), 1);

    // Unlinking in Flim then only erases.
    let unlinking = core.clone();
    tokio::task::spawn_blocking(move || unlinking.unlink())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(core.link_state().unwrap(), LinkState::NotLinked);
}

#[tokio::test]
async fn d012_the_core_names_the_users_own_account() {
    let pair = pair().await;
    let core = Core::new(
        pair.directory.path().to_str().unwrap().to_owned(),
        pair.key.as_bytes().to_vec(),
    )
    .unwrap();
    let own = core.own_id().unwrap().expect("a linked account");
    let account = account::Account::load(pair.db()).unwrap().unwrap();
    assert_eq!(
        own,
        libsignal_protocol::ServiceId::from(account.aci()).service_id_string()
    );
    let core_for_erasing = core.clone();
    tokio::task::spawn_blocking(move || core_for_erasing.delete_everything())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(core.own_id().unwrap(), None);
}
