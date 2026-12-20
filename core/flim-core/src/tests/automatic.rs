// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

//! Who uses Flim, and answering automatically (decision 021).

use prost::Message;

use super::{Pair, pair};
use crate::{
    automatic::{self, GROUP_WAIT_MS, SILENT_FOR_MS, USER_FOR_MS},
    chats,
    flim_data::FlimData,
    messages::{self, ChatId},
};

fn with_field(pair: &Pair, at: u64, automatic: bool) {
    let mut data = FlimData::new();
    data.automatic = automatic;
    pair.they_send(
        at,
        libsignal_service::content::DataMessage {
            body: Some("hi".into()),
            flim_data: Some(data.encode_to_vec()),
            ..Default::default()
        },
    );
}

fn known(pair: &Pair) {
    chats::accepted(pair.db(), &pair.chat()).unwrap();
}

fn waiting(pair: &Pair) -> u32 {
    pair.db()
        .run(|c| {
            c.query_row("SELECT COUNT(*) FROM automatic_answers", [], |row| {
                row.get(0)
            })
        })
        .unwrap()
}

#[tokio::test]
async fn d021_a_person_is_a_flim_user_for_90_days_after_their_latest_message_with_the_field() {
    let pair = pair().await;
    let now = messages::now();
    assert!(!automatic::is_flim_user(pair.db(), &pair.sender_id(), now).unwrap());
    messages::saw_flim_user(pair.db(), &pair.sender_id(), now - USER_FOR_MS + 1_000).unwrap();
    assert!(automatic::is_flim_user(pair.db(), &pair.sender_id(), now).unwrap());
    // An older message that arrives later changes nothing.
    messages::saw_flim_user(pair.db(), &pair.sender_id(), now - USER_FOR_MS - 1_000).unwrap();
    assert!(automatic::is_flim_user(pair.db(), &pair.sender_id(), now).unwrap());
    assert!(!automatic::is_flim_user(pair.db(), &pair.sender_id(), now + 2_000).unwrap());
}

#[tokio::test]
async fn d021_a_group_uses_flim_only_if_every_other_member_does() {
    let pair = pair().await;
    let now = messages::now();
    let group = ChatId::Group([9; 32]);
    let other =
        libsignal_protocol::ServiceId::from(libsignal_core::Aci::from(uuid::Uuid::from_u128(0x77)));
    messages::saw_flim_user(pair.db(), &pair.sender_id(), now).unwrap();
    assert!(automatic::chat_uses_flim(pair.db(), &group, &[pair.sender_id()], now).unwrap());
    assert!(
        !automatic::chat_uses_flim(pair.db(), &group, &[pair.sender_id(), other], now).unwrap()
    );
    messages::saw_flim_user(pair.db(), &other, now).unwrap();
    assert!(automatic::chat_uses_flim(pair.db(), &group, &[pair.sender_id(), other], now).unwrap());
    assert!(!automatic::chat_uses_flim(pair.db(), &group, &[], now).unwrap());
}

#[tokio::test]
async fn d021_the_first_message_with_the_field_is_answered_once_and_the_next_is_not() {
    let pair = pair().await;
    known(&pair);
    with_field(&pair, 1_000, false);
    assert_eq!(automatic::due(pair.db(), messages::now()).unwrap().len(), 1);
    // Answered: this Flim has now sent the field.
    automatic::sent_field(pair.db(), &pair.chat(), messages::now()).unwrap();
    automatic::done(pair.db(), &pair.chat()).unwrap();
    with_field(&pair, 2_000, false);
    assert_eq!(waiting(&pair), 0);
}

#[tokio::test]
async fn d021_a_chat_where_the_field_was_not_sent_for_60_days_is_answered_again() {
    let pair = pair().await;
    known(&pair);
    with_field(&pair, 1_000, false);
    automatic::done(pair.db(), &pair.chat()).unwrap();
    let long_ago = messages::now() - SILENT_FOR_MS - 1_000;
    automatic::sent_field(pair.db(), &pair.chat(), long_ago).unwrap();
    with_field(&pair, 2_000, false);
    assert_eq!(waiting(&pair), 1);
}

#[tokio::test]
async fn d021_an_automatic_answer_is_never_answered() {
    let pair = pair().await;
    known(&pair);
    with_field(&pair, 1_000, true);
    assert_eq!(waiting(&pair), 0);
    // But it shows that the person uses Flim.
    assert!(
        messages::flim_user_seen(pair.db(), &pair.sender_id())
            .unwrap()
            .is_some()
    );
}

#[tokio::test]
async fn d021_nobody_is_answered_who_is_waiting_for_approval_or_blocked() {
    let pair = pair().await;
    with_field(&pair, 1_000, false);
    assert_eq!(waiting(&pair), 0);
    known(&pair);
    crate::blocking::add_locally(pair.db(), &pair.chat()).unwrap();
    with_field(&pair, 2_000, false);
    assert_eq!(waiting(&pair), 0);
}

#[tokio::test]
async fn d021_an_answer_in_a_group_waits_and_is_skipped_if_the_user_wrote_meanwhile() {
    let pair = pair().await;
    let group = ChatId::Group([4; 32]);
    chats::accepted(pair.db(), &group).unwrap();
    let now = messages::now();
    let data = FlimData::new();
    automatic::arrived(pair.db(), &group, &data, true, now).unwrap();
    let due: i64 = pair
        .db()
        .run(|c| c.query_row("SELECT due FROM automatic_answers", [], |row| row.get(0)))
        .unwrap();
    assert!((now as i64..=(now + GROUP_WAIT_MS) as i64).contains(&due));
    assert!(
        automatic::due(pair.db(), now + GROUP_WAIT_MS + 1)
            .unwrap()
            .len()
            == 1
    );
    // The user writes there: their message carries the field, so no answer is needed.
    pair.db()
        .run(|c| {
            c.execute(
                "INSERT INTO messages (chat_id, sender, sent_at, received_at, outgoing, kind, body, read)
                 VALUES (?1, 'me', ?2, ?2, 1, 0, 'hello', 1)",
                rusqlite::params![group.to_text(), (now + 10) as i64],
            )
        })
        .unwrap();
    assert!(
        automatic::due(pair.db(), now + GROUP_WAIT_MS + 1)
            .unwrap()
            .is_empty()
    );
    assert_eq!(waiting(&pair), 0);
}
