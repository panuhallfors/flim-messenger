// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

//! Conversations (decision 012) and what Flim cannot show (decision 013).

use chrono::{TimeZone, Utc};
use libsignal_service::{
    content::{Content, ContentBody, DataMessage, Metadata},
    proto::{EditMessage, ReceiptMessage, data_message, receipt_message},
};
use prost::Message;

use super::{Pair, pair};
use crate::{
    conversation::{self, ChatEvent},
    messages::{self, MessageKind, MessageState, StoredMessage},
    receive::{Outcome, apply},
    send,
};

pub(super) fn metadata(sender: libsignal_protocol::ServiceId, at: u64) -> Metadata {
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
    pub(super) fn they_deliver(&self, at: u64, body: ContentBody) -> Outcome {
        let content = Content {
            metadata: metadata(self.sender_id(), at),
            body,
        };
        apply(self.db(), &self.client.account, content).unwrap()
    }

    pub(super) fn they_send(&self, at: u64, message: DataMessage) -> Outcome {
        let message = DataMessage {
            timestamp: Some(at),
            ..message
        };
        self.they_deliver(at, ContentBody::DataMessage(message))
    }

    pub(super) fn they_write(&self, at: u64, body: &str) -> Outcome {
        self.they_send(
            at,
            DataMessage {
                body: Some(body.to_owned()),
                ..DataMessage::default()
            },
        )
    }

    pub(super) fn stored(&self, at: u64) -> StoredMessage {
        messages::find(
            self.db(),
            &self.chat().to_text(),
            &self.sender_id().service_id_string(),
            at,
        )
        .unwrap()
        .unwrap()
    }

    pub(super) fn reaction(&self, at: u64, emoji: &str, remove: bool, target: u64) -> Outcome {
        self.they_send(
            at,
            DataMessage {
                reaction: Some(data_message::Reaction {
                    emoji: Some(emoji.to_owned()),
                    remove: Some(remove),
                    target_author_aci: Some(self.sender_id().service_id_string()),
                    target_sent_timestamp: Some(target),
                    ..Default::default()
                }),
                ..DataMessage::default()
            },
        )
    }

    fn edit(&self, at: u64, target: u64, body: &str) {
        self.they_deliver(
            at,
            ContentBody::EditMessage(EditMessage {
                target_sent_timestamp: Some(target),
                data_message: Some(DataMessage {
                    body: Some(body.to_owned()),
                    timestamp: Some(at),
                    ..DataMessage::default()
                }),
            }),
        );
    }

    pub(super) fn delete(&self, at: u64, target: u64) {
        self.they_send(
            at,
            DataMessage {
                delete: Some(data_message::Delete {
                    target_sent_timestamp: Some(target),
                }),
                ..DataMessage::default()
            },
        );
    }

    /// One of the user's own messages that is waiting to be sent.
    pub(super) fn written(&self, text: &str) -> StoredMessage {
        send::write_text(&self.client, &self.chat(), text, None, None).unwrap()
    }

    fn receipt(&self, kind: receipt_message::Type, sent_at: u64) {
        self.they_deliver(
            9_000,
            ContentBody::ReceiptMessage(ReceiptMessage {
                r#type: Some(kind as i32),
                timestamp: vec![sent_at],
            }),
        );
    }
}

#[tokio::test]
async fn d012_a_reply_shows_the_message_it_answers() {
    let pair = pair().await;
    pair.they_write(1_000, "lunch?");
    let reply = pair.they_send(
        2_000,
        DataMessage {
            body: Some("sure".into()),
            quote: Some(data_message::Quote {
                id: Some(1_000),
                author_aci: Some(pair.sender_id().service_id_string()),
                text: Some("lunch?".into()),
                ..Default::default()
            }),
            ..DataMessage::default()
        },
    );
    let Outcome::NewMessage(reply) = reply else {
        panic!("not a new message")
    };
    let quote = reply.quote.unwrap();
    assert_eq!((quote.sent_at, quote.body.as_str()), (1_000, "lunch?"));
    // Written here, a reply names the message it answers too.
    let mine = send::write_text(&pair.client, &pair.chat(), "yes", Some(reply.id), None).unwrap();
    assert_eq!(mine.quote.unwrap().body, "sure");
}

#[tokio::test]
async fn d012_a_reply_cannot_be_written_to_what_is_not_there() {
    let pair = pair().await;
    pair.they_write(1_000, "hello");
    pair.delete(1_500, 1_000);
    let deleted = pair.stored(1_000).id;
    assert!(send::write_text(&pair.client, &pair.chat(), "x", Some(deleted), None).is_err());
    assert!(send::write_text(&pair.client, &pair.chat(), "x", Some(9_999), None).is_err());
}

#[tokio::test]
async fn d012_each_person_has_one_reaction_and_can_change_or_remove_it() {
    let pair = pair().await;
    pair.they_write(1_000, "hello");
    let shown = |pair: &Pair| -> Vec<String> {
        messages::reactions(pair.db(), &pair.stored(1_000))
            .unwrap()
            .into_iter()
            .map(|reaction| reaction.emoji)
            .collect()
    };
    pair.reaction(2_000, "👍", false, 1_000);
    pair.reaction(3_000, "❤️", false, 1_000);
    assert_eq!(shown(&pair), ["❤️"]);
    // An older one that arrives late does not win.
    pair.reaction(2_500, "😂", false, 1_000);
    assert_eq!(shown(&pair), ["❤️"]);
    pair.reaction(4_000, "❤️", true, 1_000);
    assert!(shown(&pair).is_empty());
}

#[tokio::test]
async fn d012_a_reaction_that_arrives_first_waits_for_its_message() {
    let pair = pair().await;
    pair.reaction(2_000, "👍", false, 1_000);
    pair.they_write(1_000, "hello");
    let reactions = messages::reactions(pair.db(), &pair.stored(1_000)).unwrap();
    assert_eq!(reactions.len(), 1);
    assert_eq!(reactions[0].emoji, "👍");
}

#[tokio::test]
async fn d012_an_edit_replaces_the_text_and_keeps_the_earlier_ones() {
    let pair = pair().await;
    pair.they_write(1_000, "helo");
    pair.edit(2_000, 1_000, "hello");
    pair.edit(3_000, 1_000, "hello there");
    let message = pair.stored(1_000);
    assert_eq!(message.body, "hello there");
    assert!(message.edited);
    assert_eq!(
        conversation::earlier_versions(pair.db(), message.id).unwrap(),
        ["helo", "hello"]
    );
    // An edit makes no new message.
    assert_eq!(pair.bodies_all(), ["hello there"]);
}

#[tokio::test]
async fn d012_an_edit_that_arrives_first_waits_for_its_message() {
    let pair = pair().await;
    pair.edit(2_000, 1_000, "hello");
    assert!(pair.bodies_all().is_empty());
    pair.they_write(1_000, "helo");
    assert_eq!(pair.stored(1_000).body, "hello");
}

#[tokio::test]
async fn d012_an_edit_from_someone_else_changes_nothing() {
    let pair = pair().await;
    let own = pair.own();
    pair.they_write(1_000, "mine");
    // The user's own device cannot edit what someone else wrote.
    apply(
        pair.db(),
        &pair.client.account,
        Content {
            metadata: metadata(own, 2_000),
            body: ContentBody::EditMessage(EditMessage {
                target_sent_timestamp: Some(1_000),
                data_message: Some(DataMessage {
                    body: Some("forged".into()),
                    ..DataMessage::default()
                }),
            }),
        },
    )
    .unwrap();
    assert_eq!(pair.stored(1_000).body, "mine");
}

#[tokio::test]
async fn d012_a_message_deleted_for_everyone_leaves_only_its_place() {
    let pair = pair().await;
    pair.they_write(1_000, "a secret");
    pair.reaction(1_500, "👍", false, 1_000);
    pair.delete(2_000, 1_000);
    let message = pair.stored(1_000);
    assert!(message.deleted);
    assert_eq!(message.body, "");
    assert!(messages::reactions(pair.db(), &message).unwrap().is_empty());
    // Nothing of the text is left on disk, only the place.
    pair.edit(3_000, 1_000, "back again");
    assert_eq!(pair.stored(1_000).body, "");
}

#[tokio::test]
async fn d012_a_deletion_that_arrives_first_waits_for_its_message() {
    let pair = pair().await;
    pair.delete(2_000, 1_000);
    pair.they_write(1_000, "too late");
    let message = pair.stored(1_000);
    assert!(message.deleted);
    assert_eq!(message.body, "");
}

#[tokio::test]
async fn d012_only_the_author_can_delete_a_message_for_everyone() {
    let pair = pair().await;
    // The user's own message.
    let mine = pair.written("mine");
    // The other person asks to delete it.
    pair.delete(5_000, mine.sent_at);
    assert!(!messages::get(pair.db(), mine.id).unwrap().unwrap().deleted);
}

#[tokio::test]
async fn d012_a_message_goes_through_sending_sent_delivered_and_read() {
    let pair = pair().await;
    // Read receipts are on (decision 019 turns them off until the account says).
    let mut mine = crate::settings::get(pair.db()).unwrap();
    mine.read_receipts = Some(true);
    crate::settings::set(pair.db(), &mine).unwrap();
    let message = pair.written("hello");
    assert_eq!(message.state, MessageState::Sending);
    messages::set_state(pair.db(), message.id, MessageState::Sent, 0).unwrap();
    let state = || messages::get(pair.db(), message.id).unwrap().unwrap().state;
    assert_eq!(state(), MessageState::Sent);

    pair.receipt(receipt_message::Type::Delivery, message.sent_at);
    assert_eq!(state(), MessageState::Delivered);
    pair.receipt(receipt_message::Type::Read, message.sent_at);
    assert_eq!(state(), MessageState::Read);
    // A late delivery receipt does not take it back.
    pair.receipt(receipt_message::Type::Delivery, message.sent_at);
    assert_eq!(state(), MessageState::Read);
    let receipts = conversation::receipts_of(pair.db(), message.id).unwrap();
    assert_eq!(receipts.len(), 1);
    assert_eq!(receipts[0].state, MessageState::Read);
}

#[tokio::test]
async fn d012_a_message_that_failed_can_be_tried_again() {
    let pair = pair().await;
    let message = pair.written("hello");
    messages::set_state(pair.db(), message.id, MessageState::Failed, 0).unwrap();
    assert!(messages::sending(pair.db()).unwrap().is_empty());
    send::retry(&pair.client, message.id).unwrap();
    assert_eq!(messages::sending(pair.db()).unwrap().len(), 1);
    // One that did not fail is not retried.
    assert!(send::retry(&pair.client, message.id).is_err());
}

#[tokio::test]
async fn d012_a_message_written_without_a_connection_waits_and_keeps_its_place() {
    let pair = pair().await;
    let first = pair.written("one");
    let second = pair.written("two");
    assert_ne!(first.sent_at, second.sent_at);
    let waiting: Vec<_> = messages::sending(pair.db())
        .unwrap()
        .into_iter()
        .map(|message| message.body)
        .collect();
    assert_eq!(waiting, ["one", "two"]);
}

#[tokio::test]
async fn d012_the_timer_of_a_chat_is_kept_in_the_messages_written_in_it() {
    let pair = pair().await;
    pair.they_send(
        1_000,
        DataMessage {
            flags: Some(2),
            expire_timer: Some(3_600),
            expire_timer_version: Some(2),
            ..DataMessage::default()
        },
    );
    let message = pair.written("soon gone");
    assert_eq!(message.expires_in, 3_600);
    // It runs from when it is sent (decision 009), not while it waits.
    assert_eq!(message.expire_start, None);
    messages::expire(pair.db(), message.sent_at + 2 * 3_600_000).unwrap();
    messages::set_state(pair.db(), message.id, MessageState::Sent, 3_600).unwrap();
    let sent = messages::get(pair.db(), message.id).unwrap().unwrap();
    assert!(sent.expire_start.is_some());
    // The change is a quiet line, once, and no message.
    let events: Vec<_> = messages::recent(pair.db(), 10)
        .unwrap()
        .into_iter()
        .filter(|message| message.kind == MessageKind::Event)
        .map(|message| ChatEvent::from_text(&message.body))
        .collect();
    assert_eq!(events, [Some(ChatEvent::TimerChanged { seconds: 3_600 })]);
}

#[tokio::test]
async fn d012_a_timer_change_that_changes_nothing_is_no_line() {
    let pair = pair().await;
    for at in [1_000, 2_000] {
        pair.they_send(
            at,
            DataMessage {
                flags: Some(2),
                expire_timer: Some(60),
                expire_timer_version: Some(1 + at as u32),
                ..DataMessage::default()
            },
        );
    }
    let lines = messages::recent(pair.db(), 10).unwrap().len();
    assert_eq!(lines, 1);
}

#[tokio::test]
async fn d013_what_flim_cannot_show_is_a_placeholder_in_the_right_place() {
    let pair = pair().await;
    pair.they_write(1_000, "before");
    let outcome = pair.they_send(
        2_000,
        DataMessage {
            payment: Some(data_message::Payment::default()),
            ..DataMessage::default()
        },
    );
    // It counts as news like any message.
    assert!(matches!(outcome, Outcome::NewMessage(ref m) if m.kind == MessageKind::Unsupported));
    pair.they_write(3_000, "after");
    let order: Vec<_> = messages::recent(pair.db(), 10)
        .unwrap()
        .into_iter()
        .rev()
        .map(|message| (message.sent_at, message.kind))
        .collect();
    assert_eq!(
        order,
        [
            (1_000, MessageKind::Text),
            (2_000, MessageKind::Unsupported),
            (3_000, MessageKind::Text)
        ]
    );
    assert_eq!(
        pair.stored(2_000).sender,
        pair.sender_id().service_id_string()
    );
}

#[tokio::test]
async fn d013_a_message_needing_a_newer_version_is_a_placeholder() {
    let pair = pair().await;
    let outcome = pair.they_send(
        1_000,
        DataMessage {
            body: Some("with something new".into()),
            required_protocol_version: Some(99),
            ..DataMessage::default()
        },
    );
    assert!(matches!(outcome, Outcome::NewMessage(ref m) if m.kind == MessageKind::Unsupported));
    // Payments and gift badges too.
    let payment = pair.they_send(
        2_000,
        DataMessage {
            payment: Some(data_message::Payment::default()),
            ..DataMessage::default()
        },
    );
    assert!(matches!(payment, Outcome::NewMessage(ref m) if m.kind == MessageKind::Unsupported));
    // The placeholder has no text, and what arrived is kept.
    assert_eq!(pair.stored(1_000).body, "");
}

#[tokio::test]
async fn d013_what_is_left_out_on_purpose_leaves_nothing_in_the_chat() {
    let pair = pair().await;
    for (at, message) in [
        (
            1_000,
            DataMessage {
                story_context: Some(data_message::StoryContext::default()),
                body: Some("a reply to a story".into()),
                ..DataMessage::default()
            },
        ),
        (2_000, DataMessage::default()),
        (
            3_000,
            DataMessage {
                unpin_message: Some(data_message::UnpinMessage::default()),
                ..DataMessage::default()
            },
        ),
    ] {
        assert!(matches!(pair.they_send(at, message), Outcome::Nothing));
    }
    assert!(pair.bodies_all().is_empty());
}

#[tokio::test]
async fn d013_a_pinned_message_is_a_quiet_line_and_no_news() {
    let pair = pair().await;
    let outcome = pair.they_send(
        1_000,
        DataMessage {
            pin_message: Some(data_message::PinMessage::default()),
            ..DataMessage::default()
        },
    );
    assert!(matches!(outcome, Outcome::Nothing));
    let line = pair.stored(1_000);
    assert_eq!(line.kind, MessageKind::Event);
    assert_eq!(ChatEvent::from_text(&line.body), Some(ChatEvent::Pinned));
}

#[tokio::test]
async fn d013_what_arrived_is_kept_and_shown_when_a_later_version_can() {
    let pair = pair().await;
    // Stored by a version that did not know what a plain text message with
    // this content was: its text is in what was kept.
    pair.they_send(
        1_000,
        DataMessage {
            payment: Some(data_message::Payment::default()),
            ..DataMessage::default()
        },
    );
    assert_eq!(conversation::reread_unsupported(pair.db()).unwrap(), 0);
    let kept = DataMessage {
        body: Some("now readable".into()),
        ..DataMessage::default()
    };
    let id = pair.stored(1_000).id;
    pair.db()
        .run(|c| {
            c.execute(
                "UPDATE messages SET original = ?1 WHERE id = ?2",
                rusqlite::params![kept.encode_to_vec(), id],
            )
        })
        .unwrap();
    assert_eq!(conversation::reread_unsupported(pair.db()).unwrap(), 1);
    let shown = pair.stored(1_000);
    assert_eq!(
        (shown.kind, shown.body.as_str()),
        (MessageKind::Text, "now readable")
    );
    // It is gone with the message.
    pair.db()
        .run(|c| {
            c.execute(
                "UPDATE messages SET expire_start = 1, expires_in = 1 WHERE id = ?1",
                [id],
            )
        })
        .unwrap();
    messages::expire(pair.db(), 10_000).unwrap();
    assert!(messages::get(pair.db(), id).unwrap().is_none());
}

mod previews {
    use std::net::IpAddr;

    use crate::link_preview::{self, Preview, first_link, is_public, parse};

    fn address(text: &str) -> IpAddr {
        text.parse().unwrap()
    }

    #[test]
    fn d012_a_preview_is_made_for_the_first_https_link_only() {
        assert_eq!(
            first_link("see https://example.com/a?b=1, and https://other.example").as_deref(),
            Some("https://example.com/a?b=1")
        );
        assert_eq!(first_link("http://example.com is not secure"), None);
        assert_eq!(first_link("no link here"), None);
        assert_eq!(
            first_link("(https://example.com/x).").as_deref(),
            Some("https://example.com/x")
        );
    }

    #[test]
    fn d012_nothing_on_the_local_network_is_fetched() {
        for local in [
            "127.0.0.1",
            "10.1.2.3",
            "172.16.0.1",
            "192.168.1.1",
            "169.254.1.1",
            "100.64.0.1",
            "0.0.0.0",
            "::1",
            "fe80::1",
            "fd00::1",
            "::ffff:192.168.1.1",
            "64:ff9b::7f00:1",
        ] {
            assert!(!is_public(address(local)), "{local}");
        }
        for public in ["93.184.216.34", "1.1.1.1", "2606:4700:4700::1111"] {
            assert!(is_public(address(public)), "{public}");
        }
    }

    #[tokio::test]
    async fn d012_a_link_to_the_local_network_or_without_https_gets_no_preview() {
        for link in [
            "https://127.0.0.1/",
            "https://localhost/",
            "https://[::1]/",
            "http://example.com/",
            "https://user:pass@example.com/",
        ] {
            assert_eq!(link_preview::fetch(link).await.unwrap(), None, "{link}");
        }
    }

    #[test]
    fn d012_the_preview_takes_what_the_page_says_about_itself() {
        let html = r#"<html><head><title>Plain title</title>
            <meta property="og:title" content="Big &amp; bold">
            <meta name='description' content='A page'></head></html>"#;
        assert_eq!(
            parse("https://example.com", html),
            Some(Preview {
                url: "https://example.com".into(),
                title: "Big & bold".into(),
                description: "A page".into(),
            })
        );
        let only_title = "<TITLE>\n Hello </TITLE>";
        assert_eq!(
            parse("https://example.com", only_title).unwrap().title,
            "Hello"
        );
        assert_eq!(parse("https://example.com", "<p>nothing</p>"), None);
    }
}

#[tokio::test]
async fn d012_a_preview_that_came_with_a_message_is_kept_and_nothing_is_fetched() {
    let pair = pair().await;
    let outcome = pair.they_send(
        1_000,
        DataMessage {
            body: Some("look https://example.com/page".into()),
            preview: vec![libsignal_service::proto::Preview {
                url: Some("https://example.com/page".into()),
                title: Some("A page".into()),
                description: Some("About it".into()),
                ..Default::default()
            }],
            ..DataMessage::default()
        },
    );
    let Outcome::NewMessage(message) = outcome else {
        panic!("not a message")
    };
    let preview = message.preview.unwrap();
    assert_eq!(
        (preview.title.as_str(), preview.description.as_str()),
        ("A page", "About it")
    );
    assert_eq!(
        pair.stored(1_000).preview.unwrap().url,
        "https://example.com/page"
    );
}

#[tokio::test]
async fn d012_the_user_changing_the_timer_is_a_line_and_applies_to_new_messages() {
    let pair = pair().await;
    let chat = pair.chat();
    conversation::timer_set(pair.db(), &chat, &pair.own(), 5_000, 600, 2).unwrap();
    let message = send::write_text(&pair.client, &chat, "soon gone", None, None).unwrap();
    assert_eq!(message.expires_in, 600);
    let line = &messages::recent(pair.db(), 10).unwrap()[1];
    assert_eq!(
        ChatEvent::from_text(&line.body),
        Some(ChatEvent::TimerChanged { seconds: 600 })
    );
    assert!(line.outgoing);
}

#[tokio::test]
async fn d013_what_was_kept_is_read_again_once_after_each_new_version() {
    let pair = pair().await;
    pair.they_send(
        1_000,
        DataMessage {
            payment: Some(data_message::Payment::default()),
            ..DataMessage::default()
        },
    );
    let id = pair.stored(1_000).id;
    let kept = DataMessage {
        body: Some("now readable".into()),
        ..DataMessage::default()
    };
    let keep = |version: &[u8]| {
        pair.db()
            .run(|c| {
                c.execute(
                    "UPDATE messages SET original = ?1 WHERE id = ?2",
                    rusqlite::params![kept.encode_to_vec(), id],
                )
            })
            .unwrap();
        pair.db().set("reread_version", version).unwrap();
    };
    keep(b"0.0.0-older");
    assert_eq!(conversation::reread_after_update(pair.db()).unwrap(), 1);
    // The same version does not look again.
    keep(env!("CARGO_PKG_VERSION").as_bytes());
    assert_eq!(conversation::reread_after_update(pair.db()).unwrap(), 0);
}

#[tokio::test]
async fn d012_a_message_deleted_for_everyone_takes_its_files_and_preview_with_it() {
    let pair = pair().await;
    pair.they_send(
        1_000,
        DataMessage {
            attachments: vec![super::media::pointer("image/jpeg", 0)],
            ..DataMessage::default()
        },
    );
    pair.delete(2_000, 1_000);
    let left: i64 = pair
        .db()
        .run(|c| c.query_row("SELECT COUNT(*) FROM attachments", [], |r| r.get(0)))
        .unwrap();
    assert_eq!(left, 0);
}

#[tokio::test]
async fn d015_an_edit_from_someone_blocked_changes_nothing() {
    let pair = pair().await;
    pair.they_write(1_000, "before");
    crate::blocking::add_locally(pair.db(), &pair.chat()).unwrap();
    pair.edit(2_000, 1_000, "after");
    assert_eq!(pair.stored(1_000).body, "before");
}

#[test]
fn d012_a_lost_connection_while_sending_is_not_a_failed_message() {
    use libsignal_service::{push_service::ServiceError, sender::MessageSenderError};
    let problem =
        |error: ServiceError| crate::Error::from(MessageSenderError::ServiceError(error)).problem();
    assert_eq!(
        problem(ServiceError::WsClosing { reason: "gone" }),
        Some(crate::Problem::Unreachable)
    );
    assert_eq!(
        problem(ServiceError::Unauthorized),
        Some(crate::Problem::Unlinked)
    );
    // A refusal of this message is final, and does not hold up the others.
    assert_eq!(problem(ServiceError::NotFoundError), None);
}

#[tokio::test]
async fn d012_what_was_read_without_a_connection_is_kept_to_be_told_later() {
    let pair = pair().await;
    pair.they_write(1_000, "hello");
    send::note_read(pair.db(), &pair.chat(), 1_000).unwrap();
    let waiting: i64 = pair
        .db()
        .run(|c| c.query_row("SELECT COUNT(*) FROM unsent_reads", [], |r| r.get(0)))
        .unwrap();
    assert_eq!(waiting, 1);
}
