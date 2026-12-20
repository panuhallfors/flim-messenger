// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

//! Safety numbers and the verified mark (decision 015).

use libsignal_protocol::{IdentityKeyPair, IdentityKeyStore};

use super::{Pair, pair};
use crate::{
    Error,
    conversation::ChatEvent,
    messages::{self, MessageKind},
    protocol::{Identity, Store},
    safety, send,
};

/// A person we have a session with has an identity key. The pair's sender
/// has not been saved as such yet, so it is saved.
async fn known(pair: &Pair) -> libsignal_protocol::IdentityKey {
    let mut store = Store::new(pair.db().clone(), Identity::Aci);
    let key = *IdentityKeyPair::generate(&mut rand::rng()).identity_key();
    let address = libsignal_protocol::ProtocolAddress::new(
        pair.sender_id().service_id_string(),
        1.try_into().unwrap(),
    );
    store.save_identity(&address, &key).await.unwrap();
    key
}

fn events(pair: &Pair) -> Vec<ChatEvent> {
    messages::recent(pair.db(), 20)
        .unwrap()
        .into_iter()
        .filter(|message| message.kind == MessageKind::Event)
        .filter_map(|message| ChatEvent::from_text(&message.body))
        .collect()
}

#[tokio::test]
async fn d015_there_is_a_number_to_compare_once_there_is_a_key() {
    let pair = pair().await;
    assert!(
        safety::number(pair.db(), &pair.own(), &pair.chat())
            .unwrap()
            .is_none()
    );
    known(&pair).await;
    let number = safety::number(pair.db(), &pair.own(), &pair.chat())
        .unwrap()
        .unwrap();
    let digits: Vec<_> = number.digits.split_whitespace().collect();
    assert_eq!(digits.len(), 12);
    assert!(digits.iter().all(|group| group.len() == 5));
    // A group has none.
    assert!(
        safety::number(
            pair.db(),
            &pair.own(),
            &crate::messages::ChatId::Group([1; 32])
        )
        .is_err()
    );
}

#[tokio::test]
async fn d015_a_scanned_code_that_matches_verifies_and_one_that_differs_does_not() {
    let pair = pair().await;
    known(&pair).await;
    let ours = safety::number(pair.db(), &pair.own(), &pair.chat())
        .unwrap()
        .unwrap();
    assert!(!safety::compare(pair.db(), &pair.own(), &pair.chat(), &mismatch(&ours.code)).unwrap());
    assert!(!safety::is_verified(pair.db(), &pair.chat()).unwrap());
    // The code the other phone shows is made from the same two keys the other
    // way round, which compares equal to ours only if the keys are the same.
    assert!(safety::compare(pair.db(), &pair.own(), &pair.chat(), &swapped(&ours.code)).unwrap());
    assert!(safety::is_verified(pair.db(), &pair.chat()).unwrap());
    assert!(safety::compare(pair.db(), &pair.own(), &pair.chat(), b"garbage").is_err());
    safety::set_verified(pair.db(), &pair.chat(), false).unwrap();
    assert!(!safety::is_verified(pair.db(), &pair.chat()).unwrap());
}

/// Another person's code: the same, with a different number inside.
fn mismatch(code: &[u8]) -> Vec<u8> {
    let mut other = code.to_vec();
    let last = other.len() - 1;
    other[last] ^= 1;
    other
}

/// What the other phone shows: the two halves exchanged.
fn swapped(code: &[u8]) -> Vec<u8> {
    // The scannable protobuf is: version, local fingerprint, remote fingerprint.
    // Exchanging the two makes the code the other side would show.
    use prost::Message;
    #[derive(Clone, PartialEq, prost::Message)]
    struct Combined {
        #[prost(uint32, optional, tag = "1")]
        version: Option<u32>,
        #[prost(bytes = "vec", optional, tag = "2")]
        local: Option<Vec<u8>>,
        #[prost(bytes = "vec", optional, tag = "3")]
        remote: Option<Vec<u8>>,
    }
    let mut combined = Combined::decode(code).unwrap();
    std::mem::swap(&mut combined.local, &mut combined.remote);
    combined.encode_to_vec()
}

#[tokio::test]
async fn d015_a_changed_number_is_a_line_and_withdraws_the_mark() {
    let pair = pair().await;
    crate::chats::accepted(pair.db(), &pair.chat()).unwrap();
    known(&pair).await;
    safety::set_verified(pair.db(), &pair.chat(), true).unwrap();
    assert!(safety::is_verified(pair.db(), &pair.chat()).unwrap());
    // The person gets a new key.
    known(&pair).await;
    assert_eq!(events(&pair), [ChatEvent::SafetyNumberChanged]);
    assert!(!safety::is_verified(pair.db(), &pair.chat()).unwrap());
    assert!(safety::needs_confirmation(pair.db(), &pair.chat()).unwrap());
}

#[tokio::test]
async fn d015_a_message_to_a_person_whose_verified_number_changed_waits_for_a_confirmation() {
    let pair = pair().await;
    known(&pair).await;
    safety::set_verified(pair.db(), &pair.chat(), true).unwrap();
    known(&pair).await;
    send::write_text(&pair.client, &pair.chat(), "hello", None, None).unwrap();
    let mut client = crate::client::Client::open(pair.db().clone()).unwrap();
    assert!(matches!(
        send::send_pending(&mut client, pair.directory.path()).await,
        Err(Error::SafetyNumberChanged)
    ));
    // It was not sent and it is not lost.
    assert_eq!(messages::sending(pair.db()).unwrap().len(), 1);
    safety::confirm_change(pair.db(), &pair.chat()).unwrap();
    assert!(!safety::needs_confirmation(pair.db(), &pair.chat()).unwrap());
}

#[tokio::test]
async fn d015_a_person_who_was_never_verified_needs_no_confirmation() {
    let pair = pair().await;
    known(&pair).await;
    known(&pair).await;
    // Someone there is no chat with, such as a member of a group: no line, and
    // no chat that would look like a message request.
    assert!(events(&pair).is_empty());
    assert!(!crate::chats::has_requests(pair.db()).unwrap());
    crate::chats::accepted(pair.db(), &pair.chat()).unwrap();
    known(&pair).await;
    assert!(!safety::needs_confirmation(pair.db(), &pair.chat()).unwrap());
    assert!(!events(&pair).is_empty());
}
