// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

//! Deleting for the user only (decisions 010 and 012).

use libsignal_service::{
    content::{Content, ContentBody, SyncMessage},
    proto::{
        AddressableMessage, ConversationIdentifier,
        addressable_message::Author,
        conversation_identifier::Identifier,
        sync_message::{
            self, DeleteForMe,
            delete_for_me::{ConversationDelete, MessageDeletes},
        },
    },
};

use super::{Pair, conversation::metadata, pair};
use crate::{chats, deletion, messages, receive::apply};

fn count(pair: &Pair) -> usize {
    messages::recent(pair.db(), 100).unwrap().len()
}

fn from_own_device(pair: &Pair, at: u64, delete: DeleteForMe) {
    let own = pair.client.own_service_id();
    let content = Content {
        metadata: metadata(own, at),
        body: ContentBody::SynchronizeMessage(SyncMessage {
            content: Some(sync_message::Content::DeleteForMe(delete)),
            ..SyncMessage::with_padding(&mut rand::rng())
        }),
    };
    apply(pair.db(), &pair.client.account, content).unwrap();
}

fn chat_of(pair: &Pair) -> ConversationIdentifier {
    ConversationIdentifier {
        identifier: Some(Identifier::ThreadServiceId(
            pair.sender_id().service_id_string(),
        )),
    }
}

fn named(pair: &Pair, sent_at: u64) -> AddressableMessage {
    AddressableMessage {
        author: Some(Author::AuthorServiceId(
            pair.sender_id().service_id_string(),
        )),
        sent_timestamp: Some(sent_at),
    }
}

#[tokio::test]
async fn d012_a_message_deleted_for_me_is_gone_and_is_told_to_the_other_devices() {
    let pair = pair().await;
    pair.they_write(1_000, "keep");
    pair.they_write(2_000, "go");
    pair.reaction(2_500, "👍", false, 2_000);
    let gone = pair.stored(2_000);

    deletion::delete_message(pair.db(), gone.id).unwrap();

    assert_eq!(pair.bodies_all(), ["keep"]);
    assert!(
        chats::search_messages(pair.db(), "go", 10)
            .unwrap()
            .is_empty()
    );
    let unsent: i64 = pair
        .db()
        .run(|c| c.query_row("SELECT COUNT(*) FROM unsent_deletes", [], |r| r.get(0)))
        .unwrap();
    assert_eq!(unsent, 1);
}

#[tokio::test]
async fn d010_a_chat_deleted_for_me_has_no_messages_and_no_pending_message_deletes() {
    let pair = pair().await;
    pair.they_write(1_000, "a");
    pair.they_write(2_000, "b");
    deletion::delete_message(pair.db(), pair.stored(1_000).id).unwrap();

    deletion::delete_chat(pair.db(), &pair.chat()).unwrap();

    assert_eq!(count(&pair), 0);
    let kept: Vec<String> = pair
        .db()
        .run(|c| {
            c.prepare("SELECT sender FROM unsent_deletes")?
                .query_map([], |r| r.get(0))?
                .collect()
        })
        .unwrap();
    assert_eq!(kept, [""], "one deletion of the whole chat");
}

#[tokio::test]
async fn d012_a_deletion_on_another_device_of_the_user_goes_here_too_and_is_not_told_back() {
    let pair = pair().await;
    pair.they_write(1_000, "keep");
    pair.they_write(2_000, "go");

    from_own_device(
        &pair,
        3_000,
        DeleteForMe {
            message_deletes: vec![MessageDeletes {
                conversation: Some(chat_of(&pair)),
                messages: vec![named(&pair, 2_000)],
            }],
            ..Default::default()
        },
    );

    assert_eq!(pair.bodies_all(), ["keep"]);
    let unsent: i64 = pair
        .db()
        .run(|c| c.query_row("SELECT COUNT(*) FROM unsent_deletes", [], |r| r.get(0)))
        .unwrap();
    assert_eq!(unsent, 0);
}

#[tokio::test]
async fn d010_a_chat_deleted_on_another_device_goes_here_and_a_partial_delete_goes_up_to_the_newest_named()
 {
    let pair = pair().await;
    pair.they_write(1_000, "a");
    pair.they_write(2_000, "b");
    pair.they_write(3_000, "c");

    from_own_device(
        &pair,
        4_000,
        DeleteForMe {
            conversation_deletes: vec![ConversationDelete {
                conversation: Some(chat_of(&pair)),
                most_recent_messages: vec![named(&pair, 2_000)],
                is_full_delete: Some(false),
                ..Default::default()
            }],
            ..Default::default()
        },
    );
    assert_eq!(pair.bodies_all(), ["c"]);

    from_own_device(
        &pair,
        5_000,
        DeleteForMe {
            conversation_deletes: vec![ConversationDelete {
                conversation: Some(chat_of(&pair)),
                is_full_delete: Some(true),
                ..Default::default()
            }],
            ..Default::default()
        },
    );
    assert_eq!(count(&pair), 0);
}

#[tokio::test]
async fn d010_a_partial_delete_follows_the_order_here_and_not_the_clock_of_the_sender() {
    let pair = pair().await;
    pair.they_write(1_000, "a");
    // Written with a clock that runs ahead, and one that runs behind.
    pair.they_write(9_000, "early, clock ahead");
    pair.they_write(2_000, "b");
    pair.they_write(500, "late, clock behind");

    from_own_device(
        &pair,
        4_000,
        DeleteForMe {
            conversation_deletes: vec![ConversationDelete {
                conversation: Some(chat_of(&pair)),
                most_recent_messages: vec![named(&pair, 2_000)],
                is_full_delete: Some(false),
                ..Default::default()
            }],
            ..Default::default()
        },
    );
    assert_eq!(pair.bodies_all(), ["late, clock behind"]);

    // Naming nothing that is known here deletes nothing.
    from_own_device(
        &pair,
        5_000,
        DeleteForMe {
            conversation_deletes: vec![ConversationDelete {
                conversation: Some(chat_of(&pair)),
                most_recent_messages: vec![named(&pair, 7_777)],
                is_full_delete: Some(false),
                ..Default::default()
            }],
            ..Default::default()
        },
    );
    assert_eq!(count(&pair), 1);
}

#[tokio::test]
async fn d012_a_deletion_from_someone_else_changes_nothing() {
    let pair = pair().await;
    pair.they_write(1_000, "mine now");
    // Only the user's own devices may send these.
    pair.they_deliver(
        2_000,
        ContentBody::SynchronizeMessage(SyncMessage {
            content: Some(sync_message::Content::DeleteForMe(DeleteForMe {
                conversation_deletes: vec![ConversationDelete {
                    conversation: Some(chat_of(&pair)),
                    is_full_delete: Some(true),
                    ..Default::default()
                }],
                ..Default::default()
            })),
            ..SyncMessage::with_padding(&mut rand::rng())
        }),
    );
    assert_eq!(pair.bodies_all(), ["mine now"]);
}
