// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

//! Calls as information (decision 018).

use libsignal_service::{
    content::{ContentBody, DataMessage},
    proto::{
        CallMessage,
        call_message::{Busy, Hangup, Offer, hangup, offer},
        data_message::GroupCallUpdate,
        sync_message::{self, CallEvent, call_event},
    },
};

use super::{Pair, pair};
use crate::{
    calls::{self, CallKind, CallLine, CallOutcome, RINGS_FOR_MS},
    chats::{self, ChatFilter},
    conversation::ChatEvent,
    messages::{self, MessageKind},
};

impl Pair {
    fn call(&self, at: u64, message: CallMessage) {
        self.they_deliver(at, ContentBody::CallMessage(message));
    }

    fn offer(&self, at: u64, id: u64, kind: offer::Type) {
        self.call(
            at,
            CallMessage {
                offer: Some(Offer {
                    id: Some(id),
                    r#type: Some(kind as i32),
                    opaque: Some(vec![1, 2, 3]),
                }),
                ..CallMessage::default()
            },
        );
    }

    pub(super) fn offer_call(&self, at: u64, id: u64) {
        self.offer(at, id, offer::Type::OfferAudioCall);
    }

    fn call_lines(&self) -> Vec<CallLine> {
        let mut found: Vec<_> = messages::recent(self.db(), 50)
            .unwrap()
            .into_iter()
            .filter(|message| message.kind == MessageKind::Event)
            .filter_map(|message| match ChatEvent::from_text(&message.body) {
                Some(ChatEvent::Call { call }) => Some((message.sent_at, call)),
                _ => None,
            })
            .collect();
        found.sort_by_key(|(at, _)| *at);
        found.into_iter().map(|(_, call)| call).collect()
    }

    fn event(&self, at: u64, id: u64, event: call_event::Event, direction: call_event::Direction) {
        let sync = libsignal_service::content::SyncMessage {
            content: Some(sync_message::Content::CallEvent(CallEvent {
                conversation_id: Some(self.sender_id().raw_uuid().as_bytes().to_vec()),
                call_id: Some(id),
                timestamp: Some(at),
                r#type: Some(call_event::Type::AudioCall as i32),
                direction: Some(direction as i32),
                event: Some(event as i32),
            })),
            ..Default::default()
        };
        let content = libsignal_service::content::Content {
            metadata: super::conversation::metadata(self.own(), at),
            body: ContentBody::SynchronizeMessage(sync),
        };
        crate::receive::apply(self.db(), &self.client.account, content).unwrap();
    }
}

/// Someone who is not waiting for approval.
fn known(pair: &Pair) {
    chats::accepted(pair.db(), &pair.chat()).unwrap();
}

#[tokio::test]
async fn d018_a_call_that_rings_shows_in_the_banner_and_stops_after_a_minute() {
    let pair = pair().await;
    known(&pair);
    let now = messages::now();
    pair.offer(now, 77, offer::Type::OfferVideoCall);
    let ringing = calls::ringing(pair.db(), now + 1_000).unwrap();
    assert_eq!(ringing.len(), 1);
    assert_eq!(
        (ringing[0].kind, ringing[0].chat_id.clone()),
        (CallKind::Video, pair.chat().to_text())
    );
    // The minute passes: nobody answered, so it was missed, and it is unread.
    assert!(
        calls::ringing(pair.db(), now + RINGS_FOR_MS)
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        pair.call_lines(),
        [CallLine {
            kind: CallKind::Video,
            outgoing: false,
            outcome: CallOutcome::Missed,
            who: None
        }]
    );
    assert_eq!(
        chats::list(pair.db(), &pair.own(), ChatFilter::Unread, now)
            .unwrap()
            .len(),
        1
    );
}

#[tokio::test]
async fn d018_an_old_call_never_rings() {
    let pair = pair().await;
    known(&pair);
    let now = messages::now();
    pair.offer(now - RINGS_FOR_MS - 1_000, 5, offer::Type::OfferAudioCall);
    assert!(calls::ringing(pair.db(), now).unwrap().is_empty());
    assert_eq!(pair.call_lines().len(), 1);
    assert_eq!(pair.call_lines()[0].outcome, CallOutcome::Missed);
}

#[tokio::test]
async fn d018_a_caller_who_gives_up_leaves_a_missed_call_and_one_answered_elsewhere_does_not() {
    let pair = pair().await;
    known(&pair);
    let now = messages::now();
    pair.offer(now, 1, offer::Type::OfferAudioCall);
    pair.call(
        now + 2_000,
        CallMessage {
            hangup: Some(Hangup {
                id: Some(1),
                r#type: Some(hangup::Type::HangupNormal as i32),
                device_id: None,
            }),
            ..CallMessage::default()
        },
    );
    assert!(calls::ringing(pair.db(), now + 3_000).unwrap().is_empty());
    assert_eq!(pair.call_lines().len(), 1);

    pair.offer(now + 10_000, 2, offer::Type::OfferAudioCall);
    pair.call(
        now + 12_000,
        CallMessage {
            hangup: Some(Hangup {
                id: Some(2),
                r#type: Some(hangup::Type::HangupAccepted as i32),
                device_id: Some(1),
            }),
            ..CallMessage::default()
        },
    );
    assert!(calls::ringing(pair.db(), now + 13_000).unwrap().is_empty());
    // Handled by another device: no second line, and not missed.
    assert_eq!(pair.call_lines().len(), 1);
    pair.offer(now + 20_000, 3, offer::Type::OfferAudioCall);
    pair.call(
        now + 21_000,
        CallMessage {
            busy: Some(Busy { id: Some(3) }),
            ..CallMessage::default()
        },
    );
    assert!(calls::ringing(pair.db(), now + 22_000).unwrap().is_empty());
}

#[tokio::test]
async fn d018_nobody_blocked_or_waiting_for_approval_makes_a_call_ring() {
    let pair = pair().await;
    let now = messages::now();
    // Not accepted: a message request.
    pair.offer(now, 1, offer::Type::OfferAudioCall);
    assert!(calls::ringing(pair.db(), now).unwrap().is_empty());
    known(&pair);
    crate::blocking::add_locally(pair.db(), &pair.chat()).unwrap();
    pair.offer(now, 2, offer::Type::OfferAudioCall);
    assert!(calls::ringing(pair.db(), now).unwrap().is_empty());
    assert!(pair.call_lines().is_empty());
}

#[tokio::test]
async fn d018_a_call_the_other_devices_handled_is_recorded_as_such() {
    let pair = pair().await;
    known(&pair);
    pair.event(
        5_000,
        9,
        call_event::Event::Accepted,
        call_event::Direction::Incoming,
    );
    pair.event(
        6_000,
        10,
        call_event::Event::NotAccepted,
        call_event::Direction::Incoming,
    );
    pair.event(
        7_000,
        11,
        call_event::Event::NotAccepted,
        call_event::Direction::Outgoing,
    );
    pair.event(
        8_000,
        12,
        call_event::Event::Accepted,
        call_event::Direction::Outgoing,
    );
    let outcomes: Vec<_> = pair
        .call_lines()
        .iter()
        .map(|line| (line.outgoing, line.outcome))
        .collect();
    assert_eq!(
        outcomes,
        [
            (false, CallOutcome::Answered),
            (false, CallOutcome::Missed),
            (true, CallOutcome::NoAnswer),
            (true, CallOutcome::Answered)
        ]
    );
    // A later event for the same call replaces the line; a deleted call goes.
    pair.event(
        6_500,
        10,
        call_event::Event::Accepted,
        call_event::Direction::Incoming,
    );
    assert_eq!(pair.call_lines()[1].outcome, CallOutcome::Answered);
    pair.event(
        9_000,
        9,
        call_event::Event::Delete,
        call_event::Direction::Incoming,
    );
    assert_eq!(pair.call_lines().len(), 3);
}

#[tokio::test]
async fn d018_a_call_answered_elsewhere_while_it_rings_stops_ringing_and_is_not_missed() {
    let pair = pair().await;
    known(&pair);
    let now = messages::now();
    pair.offer(now, 40, offer::Type::OfferAudioCall);
    assert_eq!(calls::ringing(pair.db(), now).unwrap().len(), 1);
    pair.event(
        now + 3_000,
        40,
        call_event::Event::Accepted,
        call_event::Direction::Incoming,
    );
    assert!(calls::ringing(pair.db(), now + 3_000).unwrap().is_empty());
    assert!(
        calls::ringing(pair.db(), now + RINGS_FOR_MS * 2)
            .unwrap()
            .is_empty()
    );
    assert_eq!(pair.call_lines().len(), 1);
    assert_eq!(pair.call_lines()[0].outcome, CallOutcome::Answered);
}

#[tokio::test]
async fn d018_a_group_call_that_someone_started_is_one_line() {
    let pair = pair().await;
    let group = libsignal_service::proto::GroupContextV2 {
        master_key: Some(vec![4; 32]),
        revision: Some(1),
        ..Default::default()
    };
    for at in [1_000, 2_000] {
        pair.they_send(
            at,
            DataMessage {
                group_v2: Some(group.clone()),
                group_call_update: Some(GroupCallUpdate {
                    era_id: Some("era-1".into()),
                }),
                ..DataMessage::default()
            },
        );
    }
    let lines = pair.call_lines();
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].kind, CallKind::Group);
    assert_eq!(
        lines[0].who.as_deref(),
        Some(pair.sender_id().service_id_string().as_str())
    );
    // A call is no message: nothing to notify and nothing unread, apart from missed calls.
    assert_eq!(
        messages::unread_in(
            pair.db(),
            &crate::messages::ChatId::Group([4; 32]).to_text()
        )
        .unwrap(),
        0
    );
}
