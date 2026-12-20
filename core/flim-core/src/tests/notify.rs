// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

//! What deserves a notification (decision 020).

use super::{Pair, pair};
use crate::{
    calls, chats, messages,
    notify::{self, NoticeKind},
    receive::Outcome,
    settings,
};

const HOUR: u64 = 60 * 60 * 1000;

fn id_of(outcome: Outcome) -> i64 {
    match outcome {
        Outcome::NewMessage(message) => message.id,
        _ => panic!("not a new message"),
    }
}

fn text(pair: &Pair, at: u64, body: &str) -> i64 {
    id_of(pair.they_send(
        at,
        libsignal_service::content::DataMessage {
            body: Some(body.to_owned()),
            ..Default::default()
        },
    ))
}

fn known(pair: &Pair) {
    chats::accepted(pair.db(), &pair.chat()).unwrap();
}

#[tokio::test]
async fn d020_a_new_message_notifies_once() {
    let pair = pair().await;
    known(&pair);
    let now = messages::now();
    let id = text(&pair, now - 1_000, "hello");
    let due = notify::due(pair.db(), now, None).unwrap();
    assert_eq!(due.len(), 1);
    assert_eq!(
        (due[0].kind, due[0].message_id, due[0].body.as_deref()),
        (NoticeKind::Message, Some(id), Some("hello"))
    );
    // The same message never rings twice.
    assert!(notify::due(pair.db(), now, None).unwrap().is_empty());
    // Delivered again by Signal: stored already, so no new notice.
    pair.they_send(
        now - 1_000,
        libsignal_service::content::DataMessage {
            body: Some("hello".to_owned()),
            ..Default::default()
        },
    );
    assert!(notify::due(pair.db(), now, None).unwrap().is_empty());
}

#[tokio::test]
async fn d020_a_request_notifies_without_its_text() {
    let pair = pair().await;
    let now = messages::now();
    text(&pair, now - 1_000, "secret words");
    let due = notify::due(pair.db(), now, None).unwrap();
    assert_eq!(due.len(), 1);
    assert_eq!(
        (due[0].kind, due[0].body.clone()),
        (NoticeKind::Request, None)
    );
}

#[tokio::test]
async fn d020_a_muted_chat_and_the_chat_on_the_screen_do_not_notify() {
    let pair = pair().await;
    known(&pair);
    let now = messages::now();
    text(&pair, now - 3_000, "one");
    pair.db()
        .run(|c| {
            c.execute(
                "INSERT OR IGNORE INTO chats (id) VALUES (?1)",
                [pair.chat().to_text()],
            )
        })
        .unwrap();
    pair.db()
        .run(|c| {
            c.execute(
                "UPDATE chats SET muted_until = ?2 WHERE id = ?1",
                rusqlite::params![pair.chat().to_text(), (now + HOUR) as i64],
            )
        })
        .unwrap();
    assert!(notify::due(pair.db(), now, None).unwrap().is_empty());
    pair.db()
        .run(|c| c.execute("UPDATE chats SET muted_until = 0", []))
        .unwrap();
    text(&pair, now - 2_000, "two");
    assert!(
        notify::due(pair.db(), now, Some(&pair.chat().to_text()))
            .unwrap()
            .is_empty()
    );
    // It was seen on the screen, so it does not come later either.
    assert!(notify::due(pair.db(), now, None).unwrap().is_empty());
}

#[tokio::test]
async fn d020_a_message_older_than_a_day_when_first_fetched_does_not_alert_but_is_unread() {
    let pair = pair().await;
    known(&pair);
    let now = messages::now();
    text(&pair, now - 25 * HOUR, "old");
    assert!(notify::due(pair.db(), now, None).unwrap().is_empty());
    assert_eq!(
        messages::unread_in(pair.db(), &pair.chat().to_text()).unwrap(),
        1
    );
}

#[tokio::test]
async fn d020_a_message_read_elsewhere_before_it_rang_does_not_ring_and_one_that_rang_is_withdrawn()
{
    let pair = pair().await;
    known(&pair);
    let now = messages::now();
    let first = text(&pair, now - 3_000, "first");
    messages::mark_read(pair.db(), &pair.chat(), now - 2_500, now).unwrap();
    assert!(notify::due(pair.db(), now, None).unwrap().is_empty());
    let second = text(&pair, now - 2_000, "second");
    let due = notify::due(pair.db(), now, None).unwrap();
    assert_eq!(due.len(), 1);
    assert_ne!(first, second);
    assert!(notify::withdrawn(pair.db()).unwrap().is_empty());
    messages::mark_read(pair.db(), &pair.chat(), now - 1_000, now).unwrap();
    assert_eq!(notify::withdrawn(pair.db()).unwrap(), [due[0].key.clone()]);
    // Said once.
    assert!(notify::withdrawn(pair.db()).unwrap().is_empty());
}

#[tokio::test]
async fn d020_a_deleted_message_is_withdrawn() {
    let pair = pair().await;
    known(&pair);
    let now = messages::now();
    let id = text(&pair, now - 2_000, "oops");
    let due = notify::due(pair.db(), now, None).unwrap();
    pair.db()
        .run(|c| c.execute("UPDATE messages SET deleted = 1 WHERE id = ?1", [id]))
        .unwrap();
    assert_eq!(notify::withdrawn(pair.db()).unwrap(), [due[0].key.clone()]);
}

#[tokio::test]
async fn d020_a_reaction_to_the_users_own_message_notifies_if_turned_on_and_only_then() {
    let pair = pair().await;
    known(&pair);
    let now = messages::now();
    let mine = pair.written("mine");
    let react = |at: u64, emoji: &str| {
        crate::conversation::react(
            pair.db(),
            &pair.chat(),
            &pair.sender_id().service_id_string(),
            &pair.own().service_id_string(),
            mine.sent_at,
            Some(emoji),
            at,
        )
        .unwrap();
    };
    react(now - 2_000, "👍");
    let due = notify::due(pair.db(), now, None).unwrap();
    assert_eq!(
        (due.len(), due[0].kind, due[0].emoji.as_deref()),
        (1, NoticeKind::Reaction, Some("👍"))
    );
    let mut mine_settings = settings::get(pair.db()).unwrap();
    mine_settings.reaction_notifications = false;
    settings::set(pair.db(), &mine_settings).unwrap();
    react(now - 1_000, "❤️");
    assert!(notify::due(pair.db(), now, None).unwrap().is_empty());
    // Their reaction to their own message is nothing to ring about.
    mine_settings.reaction_notifications = true;
    settings::set(pair.db(), &mine_settings).unwrap();
    let theirs = text(&pair, now - 500, "theirs");
    let _ = notify::due(pair.db(), now, None).unwrap();
    let their = messages::get(pair.db(), theirs).unwrap().unwrap();
    crate::conversation::react(
        pair.db(),
        &pair.chat(),
        &pair.sender_id().service_id_string(),
        &pair.sender_id().service_id_string(),
        their.sent_at,
        Some("👍"),
        now,
    )
    .unwrap();
    assert!(notify::due(pair.db(), now, None).unwrap().is_empty());
    // Nor is the user's own, from another device.
    crate::conversation::react(
        pair.db(),
        &pair.chat(),
        &pair.own().service_id_string(),
        &pair.own().service_id_string(),
        mine.sent_at,
        Some("👍"),
        now,
    )
    .unwrap();
    assert!(notify::due(pair.db(), now, None).unwrap().is_empty());
}

#[tokio::test]
async fn d020_a_message_that_comes_after_an_expired_one_still_notifies() {
    let pair = pair().await;
    known(&pair);
    let now = messages::now();
    let first = text(&pair, now - 3_000, "gone");
    assert_eq!(notify::due(pair.db(), now, None).unwrap().len(), 1);
    pair.db()
        .run(|c| c.execute("DELETE FROM messages WHERE id = ?1", [first]))
        .unwrap();
    text(&pair, now - 2_000, "new");
    assert_eq!(notify::due(pair.db(), now, None).unwrap().len(), 1);
}

#[tokio::test]
async fn d020_a_missed_call_notifies_once_and_one_answered_elsewhere_does_not() {
    let pair = pair().await;
    known(&pair);
    let now = messages::now();
    pair.offer_call(now - 70_000, 1);
    let due = notify::due(pair.db(), now, None).unwrap();
    assert_eq!(due.len(), 1);
    assert_eq!(due[0].kind, NoticeKind::MissedCall);
    calls::settle(pair.db(), now).unwrap();
    assert!(notify::due(pair.db(), now, None).unwrap().is_empty());
    // Seen in the chat: the notice goes.
    assert!(notify::withdrawn(pair.db()).unwrap().is_empty());
    messages::mark_read(pair.db(), &pair.chat(), now, now).unwrap();
    assert_eq!(notify::withdrawn(pair.db()).unwrap(), [due[0].key.clone()]);
}
