// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

//! Polls, contact cards, places and forwarding (decisions 012 and 016).

use libsignal_service::{
    content::DataMessage,
    proto::data_message::{Contact, PollCreate, PollTerminate, PollVote, contact},
};

use super::{Pair, pair};
use crate::{
    Error,
    messages::{self, ChatId, MessageKind},
    receive::Outcome,
    send,
    shared::{self, ContactCard},
};

fn options(texts: &[&str]) -> Vec<String> {
    texts.iter().map(|t| (*t).to_owned()).collect()
}

fn they_ask(pair: &Pair, at: u64, multiple: bool) {
    pair.they_send(
        at,
        DataMessage {
            poll_create: Some(PollCreate {
                question: Some("Pizza?".into()),
                allow_multiple: Some(multiple),
                options: options(&["Yes", "No", "Later"]),
            }),
            ..DataMessage::default()
        },
    );
}

fn they_vote(pair: &Pair, at: u64, poll_at: u64, count: u32, choices: &[u32]) {
    pair.they_send(
        at,
        DataMessage {
            poll_vote: Some(PollVote {
                target_author_aci_binary: Some(pair.sender_id().raw_uuid().into_bytes().to_vec()),
                target_sent_timestamp: Some(poll_at),
                option_indexes: choices.to_vec(),
                vote_count: Some(count),
            }),
            ..DataMessage::default()
        },
    );
}

fn view(pair: &Pair, poll_at: u64) -> shared::PollView {
    let id = pair.stored(poll_at).id;
    shared::poll(
        pair.db(),
        id,
        &pair.client.own_service_id().service_id_string(),
    )
    .unwrap()
    .unwrap()
}

#[tokio::test]
async fn d016_a_poll_arrives_as_a_message_of_its_own_with_its_question() {
    let pair = pair().await;
    pair.they_write(500, "before");
    let outcome = {
        pair.they_send(
            1_000,
            DataMessage {
                poll_create: Some(PollCreate {
                    question: Some("Pizza?".into()),
                    allow_multiple: Some(false),
                    options: options(&["Yes", "No"]),
                }),
                ..DataMessage::default()
            },
        )
    };
    assert!(matches!(outcome, Outcome::NewMessage(ref m) if m.kind == MessageKind::Poll));
    assert_eq!(pair.stored(1_000).body, "Pizza?");
    let poll = view(&pair, 1_000);
    assert_eq!(poll.options.len(), 2);
    assert_eq!((poll.closed, poll.voters), (false, 0));
}

#[tokio::test]
async fn d016_only_the_newest_vote_of_each_person_counts_and_a_vote_can_be_taken_back() {
    let pair = pair().await;
    they_ask(&pair, 1_000, false);
    they_vote(&pair, 2_000, 1_000, 1, &[0]);
    assert_eq!(view(&pair, 1_000).options[0].voters.len(), 1);

    they_vote(&pair, 3_000, 1_000, 2, &[1]);
    let poll = view(&pair, 1_000);
    assert_eq!(
        (poll.options[0].voters.len(), poll.options[1].voters.len()),
        (0, 1)
    );

    // An older vote arriving late changes nothing.
    they_vote(&pair, 3_500, 1_000, 1, &[2]);
    assert_eq!(view(&pair, 1_000).options[1].voters.len(), 1);

    // No choices takes the vote back.
    they_vote(&pair, 4_000, 1_000, 3, &[]);
    assert_eq!(view(&pair, 1_000).voters, 0);
}

#[tokio::test]
async fn d016_votes_that_arrive_before_their_poll_wait_for_it() {
    let pair = pair().await;
    they_vote(&pair, 2_000, 1_000, 1, &[0]);
    they_vote(&pair, 3_000, 1_000, 2, &[1]);
    // A vote for a message that is not a poll is not kept.
    pair.they_write(1_500, "not a poll");
    they_vote(&pair, 3_500, 1_500, 1, &[0]);
    let waiting = |pair: &Pair| -> i64 {
        pair.db()
            .run(|c| c.query_row("SELECT COUNT(*) FROM waiting_changes", [], |r| r.get(0)))
            .unwrap()
    };
    assert_eq!(waiting(&pair), 2);

    they_ask(&pair, 1_000, false);
    let poll = view(&pair, 1_000);
    // Only the newest of the person's votes counts.
    assert_eq!(
        (poll.options[0].voters.len(), poll.options[1].voters.len()),
        (0, 1)
    );
    assert_eq!(waiting(&pair), 0);
}

#[tokio::test]
async fn d016_a_vote_the_poll_cannot_take_is_not_counted() {
    let pair = pair().await;
    they_ask(&pair, 1_000, false);
    they_vote(&pair, 2_000, 1_000, 1, &[7]);
    they_vote(&pair, 2_100, 1_000, 2, &[0, 1]);
    assert_eq!(
        view(&pair, 1_000).voters,
        0,
        "outside, and two in a single-choice poll"
    );

    they_ask(&pair, 3_000, true);
    they_vote(&pair, 3_100, 3_000, 1, &[0, 2]);
    assert_eq!(view(&pair, 3_000).voters, 1);

    // A vote for a message that is not a poll, or not there, is nothing.
    pair.they_write(4_000, "text");
    they_vote(&pair, 4_100, 4_000, 1, &[0]);
    they_vote(&pair, 4_200, 9_999, 1, &[0]);
    assert_eq!(pair.bodies_all().len(), 3);
}

#[tokio::test]
async fn d016_a_poll_is_closed_by_its_author_and_then_takes_no_votes() {
    let pair = pair().await;
    they_ask(&pair, 1_000, false);
    pair.they_send(
        2_000,
        DataMessage {
            poll_terminate: Some(PollTerminate {
                target_sent_timestamp: Some(1_000),
            }),
            ..DataMessage::default()
        },
    );
    assert!(view(&pair, 1_000).closed);
    they_vote(&pair, 3_000, 1_000, 1, &[0]);
    assert_eq!(view(&pair, 1_000).voters, 0);
}

#[tokio::test]
async fn d016_a_poll_needs_a_question_and_two_to_ten_choices() {
    let pair = pair().await;
    let chat = pair.chat();
    let write = |question: &str, choices: Vec<String>| {
        send::write_poll(&pair.client, &chat, question, &choices, false)
    };
    assert!(write("", options(&["a", "b"])).is_err());
    assert!(write("Q", options(&["a"])).is_err());
    assert!(write("Q", options(&["a", " "])).is_err());
    assert!(write("Q", (0..11).map(|n| n.to_string()).collect()).is_err());
    assert!(write(&"x".repeat(101), options(&["a", "b"])).is_err());
    let poll = write("Q", options(&["a", "b"])).unwrap();
    assert_eq!(poll.kind, MessageKind::Poll);
    assert_eq!(poll.body, "Q");
    // Nothing was kept of the refused ones.
    assert_eq!(messages::recent(pair.db(), 10).unwrap().len(), 1);
}

#[tokio::test]
async fn d016_the_user_votes_once_in_a_poll_that_is_open_with_choices_it_has() {
    let pair = pair().await;
    let own = pair.client.own_service_id().service_id_string();
    let poll = send::write_poll(
        &pair.client,
        &pair.chat(),
        "Q",
        &options(&["a", "b"]),
        false,
    )
    .unwrap();
    assert_eq!(
        shared::check_vote(pair.db(), poll.id, &own, &[1]).unwrap(),
        1
    );
    assert!(shared::check_vote(pair.db(), poll.id, &own, &[0, 1]).is_err());
    assert!(shared::check_vote(pair.db(), poll.id, &own, &[2]).is_err());
    shared::vote_cast(pair.db(), poll.id, &own, 1, &[1]).unwrap();
    assert_eq!(
        shared::check_vote(pair.db(), poll.id, &own, &[0]).unwrap(),
        2
    );
    shared::closed(pair.db(), poll.id).unwrap();
    assert!(matches!(
        shared::check_vote(pair.db(), poll.id, &own, &[0]),
        Err(Error::NotAllowed)
    ));
}

#[tokio::test]
async fn d016_a_contact_card_arrives_and_is_written_with_a_name_and_numbers() {
    let pair = pair().await;
    let outcome = pair.they_send(
        1_000,
        DataMessage {
            contact: vec![Contact {
                name: Some(contact::Name {
                    given_name: Some("Anni".into()),
                    family_name: Some("Virtanen".into()),
                    ..Default::default()
                }),
                number: vec![contact::Phone {
                    value: Some("+358401234567".into()),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..DataMessage::default()
        },
    );
    assert!(matches!(outcome, Outcome::NewMessage(ref m) if m.kind == MessageKind::Contact));
    let card = shared::card(pair.db(), pair.stored(1_000).id)
        .unwrap()
        .unwrap();
    assert_eq!(card.display_name(), "Anni Virtanen");
    assert_eq!(card.numbers, ["+358401234567"]);

    let own = ContactCard {
        given_name: "Juho".into(),
        numbers: options(&["+358401111111"]),
        ..Default::default()
    };
    let written = send::write_contact(&pair.client, &pair.chat(), &own).unwrap();
    assert_eq!(
        (written.kind, written.body.as_str()),
        (MessageKind::Contact, "Juho")
    );
    assert!(send::write_contact(&pair.client, &pair.chat(), &ContactCard::default()).is_err());
    // What goes out is what comes in.
    let back = own.to_proto();
    assert_eq!(back.number[0].value.as_deref(), Some("+358401111111"));
}

#[tokio::test]
async fn d016_a_place_is_a_link_to_a_map_that_works_everywhere() {
    let pair = pair().await;
    let place = send::write_location(&pair.client, &pair.chat(), 60.1699, 24.9384, None).unwrap();
    assert_eq!(
        place.body,
        "https://www.google.com/maps?q=60.169900,24.938400"
    );
    let south =
        send::write_location(&pair.client, &pair.chat(), -33.8688, -151.2093, None).unwrap();
    assert!(south.body.ends_with("?q=-33.868800,-151.209300"));
    for (lat, lon) in [(91.0, 0.0), (0.0, 181.0), (f64::NAN, 0.0)] {
        assert!(send::write_location(&pair.client, &pair.chat(), lat, lon, None).is_err());
    }
}

fn other_chat() -> ChatId {
    ChatId::Contact(
        libsignal_protocol::ServiceId::parse_from_service_id_string(
            &uuid::Uuid::from_u128(5).to_string(),
        )
        .unwrap(),
    )
}

#[tokio::test]
async fn d012_a_message_is_forwarded_as_a_copy_without_its_quote() {
    let pair = pair().await;
    let folder = pair.directory.path().join("files");
    std::fs::create_dir_all(&folder).unwrap();
    pair.they_write(1_000, "original");
    let reply = send::write_text(
        &pair.client,
        &pair.chat(),
        "answer",
        Some(pair.stored(1_000).id),
        None,
    )
    .unwrap();
    assert!(reply.quote.is_some());

    let copy = send::forward(&pair.client, &folder, reply.id, &other_chat()).unwrap();
    assert_eq!(copy.chat_id, other_chat().to_text());
    assert_eq!((copy.body.as_str(), copy.quote.is_none()), ("answer", true));
    assert!(copy.outgoing);

    let card = send::write_contact(
        &pair.client,
        &pair.chat(),
        &ContactCard {
            given_name: "Juho".into(),
            ..Default::default()
        },
    )
    .unwrap();
    let forwarded = send::forward(&pair.client, &folder, card.id, &other_chat()).unwrap();
    assert_eq!(forwarded.kind, MessageKind::Contact);
    assert_eq!(
        shared::card(pair.db(), forwarded.id)
            .unwrap()
            .unwrap()
            .given_name,
        "Juho"
    );
}

#[tokio::test]
async fn d012_what_cannot_be_forwarded_is_refused() {
    let pair = pair().await;
    let folder = pair.directory.path().to_path_buf();
    they_ask(&pair, 1_000, false);
    pair.they_write(2_000, "gone");
    pair.delete(3_000, 2_000);
    let poll = pair.stored(1_000).id;
    let deleted = pair.stored(2_000).id;
    assert!(send::forward(&pair.client, &folder, poll, &other_chat()).is_err());
    assert!(send::forward(&pair.client, &folder, deleted, &other_chat()).is_err());
    assert!(send::forward(&pair.client, &folder, 9_999, &other_chat()).is_err());
    assert_eq!(
        messages::recent(pair.db(), 10)
            .unwrap()
            .iter()
            .filter(|m| m.outgoing)
            .count(),
        0
    );
}

#[test]
fn d016_a_poll_from_someone_else_with_too_few_or_too_many_choices_is_the_plain_message() {
    use crate::conversation::{Shown, classify};
    use libsignal_service::proto::data_message::PollCreate;
    let poll = |n: usize| DataMessage {
        poll_create: Some(PollCreate {
            question: Some("Where?".into()),
            options: (0..n).map(|i| i.to_string()).collect(),
            allow_multiple: None,
        }),
        ..Default::default()
    };
    assert!(matches!(classify(&poll(2)), Shown::Kind(..)));
    assert!(matches!(classify(&poll(10)), Shown::Kind(..)));
    assert!(!matches!(classify(&poll(1)), Shown::Kind(..)));
    assert!(!matches!(classify(&poll(11)), Shown::Kind(..)));
}
