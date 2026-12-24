// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

//! What the account's storage gives the phone (decisions 008 and 010). The
//! records are made here: reading them from Signal is checked live.

use std::collections::HashSet;

use libsignal_service::proto::{
    AccountRecord, ContactRecord, GroupV2Record, StorageRecord, account_record,
    account_record::pinned_conversation::Identifier, storage_record::Record,
};

use super::{Pair, pair};
use crate::{
    chats::{self, ChatFilter, ChatSummary},
    contacts,
    messages::ChatId,
    storage::{self, SyncState},
};

const ANNI: &str = "00000000-0000-0000-0000-00000000000a";
const JUHO: &str = "00000000-0000-0000-0000-00000000000b";

/// Takes `records` as all that the storage now has.
fn read(pair: &Pair, records: Vec<Record>) {
    let records: Vec<(Vec<u8>, StorageRecord)> = records
        .into_iter()
        .map(|record| {
            let record = StorageRecord {
                record: Some(record),
            };
            let id = prost::Message::encode_to_vec(&record);
            (id, record)
        })
        .collect();
    let current: HashSet<Vec<u8>> = records.iter().map(|(id, _)| id.clone()).collect();
    storage::keep(pair.db(), &records).unwrap();
    storage::apply(pair.db(), &pair.client.own_service_id(), &current).unwrap();
}

fn list(pair: &Pair) -> Vec<ChatSummary> {
    chats::list(
        pair.db(),
        &pair.client.own_service_id(),
        ChatFilter::All,
        1_000,
    )
    .unwrap()
}

fn person(aci: &str) -> ContactRecord {
    ContactRecord {
        aci: aci.to_owned(),
        whitelisted: true,
        ..ContactRecord::default()
    }
}

fn group(key: u8) -> GroupV2Record {
    GroupV2Record {
        master_key: vec![key; 32],
        whitelisted: true,
        ..GroupV2Record::default()
    }
}

#[tokio::test]
async fn d010_contacts_are_named_by_the_first_name_there_is() {
    let pair = pair().await;
    read(
        &pair,
        vec![
            Record::Contact(ContactRecord {
                given_name: "Juho profile".into(),
                system_given_name: "Juho".into(),
                system_family_name: "Virtanen".into(),
                ..person(JUHO)
            }),
            Record::Contact(ContactRecord {
                given_name: "Anni".into(),
                ..person(ANNI)
            }),
            // Named in a group, but not someone to start a chat with.
            Record::Contact(ContactRecord {
                given_name: "Stranger".into(),
                whitelisted: false,
                ..person("00000000-0000-0000-0000-00000000000c")
            }),
        ],
    );
    let names: Vec<_> = contacts::list(pair.db())
        .unwrap()
        .into_iter()
        .filter_map(|contact| contact.name)
        .collect();
    assert_eq!(names, ["Anni", "Juho Virtanen"]);
    let stranger = contacts::get(pair.db(), "00000000-0000-0000-0000-00000000000c")
        .unwrap()
        .unwrap();
    assert_eq!(stranger.name.as_deref(), Some("Stranger"));
}

#[tokio::test]
async fn d008_groups_and_pinned_chats_appear_without_a_message() {
    let pair = pair().await;
    read(
        &pair,
        vec![
            Record::GroupV2(group(1)),
            // Neither shared with nor blocked groups are shown.
            Record::GroupV2(GroupV2Record {
                blocked: true,
                ..group(2)
            }),
            Record::Contact(person(ANNI)),
            Record::Contact(person(JUHO)),
            Record::Account(AccountRecord {
                pinned_conversations: vec![account_record::PinnedConversation {
                    identifier: Some(Identifier::Contact(
                        account_record::pinned_conversation::Contact {
                            service_id: JUHO.into(),
                            ..Default::default()
                        },
                    )),
                }],
                ..AccountRecord::default()
            }),
        ],
    );
    let shown: Vec<_> = list(&pair).into_iter().map(|chat| chat.chat_id).collect();
    assert_eq!(
        shown,
        [format!("c:{JUHO}"), ChatId::Group([1; 32]).to_text()]
    );
}

#[tokio::test]
async fn d008_what_the_storage_no_longer_says_is_undone() {
    let pair = pair().await;
    let chat = pair.someone_else_writes(0xa, 500, "hello");
    read(
        &pair,
        vec![Record::Contact(ContactRecord {
            muted_until_timestamp: u64::MAX,
            marked_unread: true,
            ..person(ANNI)
        })],
    );
    let summary = list(&pair)
        .into_iter()
        .find(|c| c.chat_id == chat.to_text());
    let summary = summary.unwrap();
    assert!(summary.muted && summary.marked_unread);
    read(&pair, vec![Record::Contact(person(ANNI))]);
    let summary = list(&pair)
        .into_iter()
        .find(|c| c.chat_id == chat.to_text());
    let summary = summary.unwrap();
    assert!(!summary.muted && !summary.marked_unread);
}

#[tokio::test]
async fn d008_a_group_deleted_here_stays_away_when_the_storage_is_read_again() {
    let pair = pair().await;
    read(&pair, vec![Record::GroupV2(group(1))]);
    chats::delete(pair.db(), &ChatId::Group([1; 32])).unwrap();
    read(
        &pair,
        vec![Record::GroupV2(GroupV2Record {
            archived: false,
            muted_until_timestamp: 5,
            ..group(1)
        })],
    );
    assert!(list(&pair).is_empty());
}

#[tokio::test]
async fn d010_the_first_sync_is_slow_after_a_while_and_then_done() {
    let pair = pair().await;
    let db = pair.db();
    assert_eq!(storage::state(db, 0).unwrap(), SyncState::Done);
    storage::start(db, 1_000).unwrap();
    assert_eq!(storage::state(db, 2_000).unwrap(), SyncState::Pending);
    assert_eq!(storage::state(db, 40_000).unwrap(), SyncState::Slow);
    // Without the key there is nothing to finish.
    storage::finish(db).unwrap();
    assert_eq!(storage::state(db, 2_000).unwrap(), SyncState::Pending);
}

#[tokio::test]
async fn d010_a_chat_begun_by_phone_number_becomes_the_accounts() {
    const PNI: &str = "00000000-0000-0000-0000-0000000000aa";
    let pair = pair().await;
    let number = ChatId::parse(&format!("c:PNI:{PNI}")).unwrap();
    pair.db()
        .run(|c| {
            c.execute(
                "INSERT INTO chats (id, accepted) VALUES (?1, 1)",
                [number.to_text()],
            )
        })
        .unwrap();
    crate::chats::set_draft(pair.db(), &number, "hello").unwrap();
    read(
        &pair,
        vec![Record::Contact(ContactRecord {
            // As newer apps write it: bytes only.
            pni_binary: uuid::Uuid::parse_str(PNI).unwrap().into_bytes().to_vec(),
            ..person(ANNI)
        })],
    );
    let account = ChatId::parse(&format!("c:{ANNI}")).unwrap();
    assert_eq!(
        chats::draft(pair.db(), &account).unwrap().as_deref(),
        Some("hello")
    );
    assert_eq!(chats::draft(pair.db(), &number).unwrap(), None);
    assert!(!chats::is_request(pair.db(), &account).unwrap());
    // An open screen, or a new lookup, finds the chat it is now.
    assert!(crate::find::current_chat(pair.db(), &number).unwrap() == account);
}

#[tokio::test]
async fn d010_an_answer_from_a_number_joins_the_chat_that_is_already_there() {
    let pair = pair().await;
    let account = pair.someone_else_writes(0xa, 500, "hello");
    let number = ChatId::parse("c:PNI:00000000-0000-0000-0000-0000000000aa").unwrap();
    chats::accepted(pair.db(), &number).unwrap();
    chats::set_draft(pair.db(), &account, "newer").unwrap();
    chats::set_draft(pair.db(), &number, "older").unwrap();
    let (ChatId::Contact(from), ChatId::Contact(to)) = (&number, &account) else {
        unreachable!()
    };
    crate::find::merge(pair.db(), from, to).unwrap();
    assert!(!chats::is_request(pair.db(), &account).unwrap());
    let draft = chats::draft(pair.db(), &account).unwrap();
    assert_eq!(draft.as_deref(), Some("newer"));
    assert_eq!(chats::draft(pair.db(), &number).unwrap(), None);
}

#[tokio::test]
async fn d008_a_group_blocked_or_gone_from_the_storage_is_no_longer_listed() {
    let pair = pair().await;
    read(
        &pair,
        vec![Record::GroupV2(group(1)), Record::GroupV2(group(2))],
    );
    assert_eq!(list(&pair).len(), 2);
    let blocked = GroupV2Record {
        blocked: true,
        ..group(1)
    };
    read(&pair, vec![Record::GroupV2(blocked)]);
    assert!(list(&pair).is_empty());
    // Back again when unblocked.
    read(&pair, vec![Record::GroupV2(group(1))]);
    assert_eq!(list(&pair).len(), 1);
}

#[tokio::test]
async fn d008_a_read_that_did_not_finish_leaves_the_sync_pending() {
    let mut pair = pair().await;
    let server = fake_signal::FakeSignal::start().await;
    storage::start(pair.db(), 1_000).unwrap();
    let pool = libsignal_account_keys::AccountEntropyPool::generate(&mut rand::rng());
    storage::keys(pair.db(), &pool.to_string()).unwrap();
    pair.client = crate::client::Client::open_for_test(
        pair.db().clone(),
        server.url(),
        server.certificate_authority(),
    )
    .unwrap();
    // The fake server has no storage.
    assert!(storage::sync(&mut pair.client).await.is_err());
    storage::finish(pair.db()).unwrap();
    assert_ne!(storage::state(pair.db(), 1_000).unwrap(), SyncState::Done);
}

#[tokio::test]
async fn d008_a_group_that_refused_us_is_listed_again_by_the_next_read() {
    let pair = pair().await;
    read(&pair, vec![Record::GroupV2(group(1))]);
    let chat = ChatId::parse(&list(&pair)[0].chat_id).unwrap();
    crate::groups::unlist(pair.db(), &chat).unwrap();
    assert!(list(&pair).is_empty());
    read(&pair, vec![Record::GroupV2(group(1))]);
    assert_eq!(list(&pair).len(), 1);
}

#[tokio::test]
async fn d008_a_mute_is_kept_for_a_contact_without_messages() {
    let pair = pair().await;
    // For good, and until a time.
    let muted = |aci: &str, until| {
        Record::Contact(ContactRecord {
            aci: aci.into(),
            whitelisted: true,
            muted_until_timestamp: until,
            ..Default::default()
        })
    };
    read(
        &pair,
        vec![
            muted("00000000-0000-0000-0000-00000000000a", u64::MAX),
            muted("00000000-0000-0000-0000-00000000000b", 2_000),
        ],
    );
    assert!(list(&pair).is_empty());
    assert_eq!(chats::muted_count(pair.db(), 1_000).unwrap(), 2);
    assert_eq!(chats::muted_count(pair.db(), 3_000).unwrap(), 1);
}
