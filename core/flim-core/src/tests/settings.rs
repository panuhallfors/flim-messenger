// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

//! What is set in Flim (decision 019).

use libsignal_service::{
    content::{ContentBody, SyncMessage},
    proto::{
        ReceiptMessage, TypingMessage, receipt_message,
        sync_message::{self, Configuration},
        typing_message::Action,
    },
};

use super::{Pair, pair};
use crate::{
    chats,
    messages::{self, MessageState},
    settings::{self, Settings, SummaryChoice},
    typing,
};

fn account_says(pair: &Pair, configuration: Configuration) {
    let content = libsignal_service::content::Content {
        metadata: super::conversation::metadata(pair.own(), 9_000),
        body: ContentBody::SynchronizeMessage(SyncMessage {
            content: Some(sync_message::Content::Configuration(configuration)),
            ..Default::default()
        }),
    };
    crate::receive::apply(pair.db(), &pair.client.account, content).unwrap();
}

#[tokio::test]
async fn d019_everything_is_off_until_the_account_says_and_then_it_follows_the_account() {
    let pair = pair().await;
    let off = settings::in_force(pair.db()).unwrap();
    assert!(!off.read_receipts && !off.typing_indicators && !off.link_previews);
    account_says(
        &pair,
        Configuration {
            read_receipts: Some(true),
            typing_indicators: Some(false),
            link_previews: Some(true),
            ..Default::default()
        },
    );
    let now = settings::in_force(pair.db()).unwrap();
    assert!(now.read_receipts && !now.typing_indicators && now.link_previews);
    // Only the user's own devices speak for the account.
    let content = libsignal_service::content::Content {
        metadata: super::conversation::metadata(pair.sender_id(), 9_500),
        body: ContentBody::SynchronizeMessage(SyncMessage {
            content: Some(sync_message::Content::Configuration(Configuration {
                read_receipts: Some(false),
                ..Default::default()
            })),
            ..Default::default()
        }),
    };
    crate::receive::apply(pair.db(), &pair.client.account, content).unwrap();
    assert!(settings::in_force(pair.db()).unwrap().read_receipts);
}

#[tokio::test]
async fn d019_a_choice_here_beats_the_account_and_going_back_follows_it_again() {
    let pair = pair().await;
    account_says(
        &pair,
        Configuration {
            read_receipts: Some(true),
            typing_indicators: Some(true),
            link_previews: Some(true),
            ..Default::default()
        },
    );
    let mut mine = settings::get(pair.db()).unwrap();
    assert_eq!(mine.read_receipts, None);
    assert!(mine.reaction_notifications);
    assert_eq!(mine.send_summaries, SummaryChoice::Ask);
    mine.read_receipts = Some(false);
    mine.reaction_notifications = false;
    mine.send_summaries = SummaryChoice::Off;
    settings::set(pair.db(), &mine).unwrap();
    assert_eq!(settings::get(pair.db()).unwrap(), mine);
    let in_force = settings::in_force(pair.db()).unwrap();
    assert!(!in_force.read_receipts && in_force.typing_indicators);
    settings::set(
        pair.db(),
        &Settings {
            read_receipts: None,
            ..mine
        },
    )
    .unwrap();
    assert!(settings::in_force(pair.db()).unwrap().read_receipts);
}

#[tokio::test]
async fn d019_with_read_receipts_off_the_user_does_not_see_others_either() {
    let pair = pair().await;
    chats::accepted(pair.db(), &pair.chat()).unwrap();
    let message = crate::send::write_text(&pair.client, &pair.chat(), "hello", None, None).unwrap();
    messages::set_state(pair.db(), message.id, MessageState::Sent, 0).unwrap();
    let receipt = |kind| {
        pair.they_deliver(
            9_000,
            ContentBody::ReceiptMessage(ReceiptMessage {
                r#type: Some(kind as i32),
                timestamp: vec![message.sent_at],
            }),
        );
    };
    receipt(receipt_message::Type::Read);
    let state = || messages::get(pair.db(), message.id).unwrap().unwrap().state;
    assert_eq!(state(), MessageState::Sent);
    // Delivery is not a read receipt.
    receipt(receipt_message::Type::Delivery);
    assert_eq!(state(), MessageState::Delivered);
    let mut mine = settings::get(pair.db()).unwrap();
    mine.read_receipts = Some(true);
    settings::set(pair.db(), &mine).unwrap();
    receipt(receipt_message::Type::Read);
    assert_eq!(state(), MessageState::Read);
}

#[tokio::test]
async fn d019_typing_shows_for_a_few_seconds_and_only_if_the_user_has_it_on() {
    let pair = pair().await;
    chats::accepted(pair.db(), &pair.chat()).unwrap();
    let typing_message = |action: Action| {
        pair.they_deliver(
            1_000,
            ContentBody::TypingMessage(TypingMessage {
                timestamp: Some(1_000),
                action: Some(action as i32),
                group_id: None,
            }),
        );
    };
    typing_message(Action::Started);
    assert!(
        typing::typing_in(pair.db(), &pair.chat(), 2_000)
            .unwrap()
            .is_empty()
    );
    let mut mine = settings::get(pair.db()).unwrap();
    mine.typing_indicators = Some(true);
    settings::set(pair.db(), &mine).unwrap();
    typing_message(Action::Started);
    let now = messages::now();
    pair.db()
        .run(|c| c.execute("UPDATE typing SET at = ?1", [now as i64]))
        .unwrap();
    assert_eq!(
        typing::typing_in(pair.db(), &pair.chat(), now + 1_000)
            .unwrap()
            .len(),
        1
    );
    assert!(
        typing::typing_in(pair.db(), &pair.chat(), now + typing::SHOWN_FOR_MS)
            .unwrap()
            .is_empty()
    );
    typing_message(Action::Started);
    typing_message(Action::Stopped);
    assert!(
        typing::typing_in(pair.db(), &pair.chat(), now)
            .unwrap()
            .is_empty()
    );
}

#[tokio::test]
async fn d019_nobody_waiting_for_approval_shows_as_typing() {
    let pair = pair().await;
    let mut mine = settings::get(pair.db()).unwrap();
    mine.typing_indicators = Some(true);
    settings::set(pair.db(), &mine).unwrap();
    pair.they_deliver(
        1_000,
        ContentBody::TypingMessage(TypingMessage {
            timestamp: Some(1_000),
            action: Some(Action::Started as i32),
            group_id: None,
        }),
    );
    let now = messages::now();
    assert!(
        typing::typing_in(pair.db(), &pair.chat(), now)
            .unwrap()
            .is_empty()
    );
}

#[tokio::test]
async fn d019_the_own_profile_is_empty_until_fetched_and_then_kept() {
    let pair = pair().await;
    assert!(crate::profile::load(pair.db()).unwrap() == Default::default());
    let own = crate::profile::OwnProfile {
        name: "Panu H".into(),
        picture: Some(vec![1, 2, 3]),
    };
    pair.db()
        .set("own_profile", &serde_json::to_vec(&own).unwrap())
        .unwrap();
    assert!(crate::profile::load(pair.db()).unwrap() == own);
}
