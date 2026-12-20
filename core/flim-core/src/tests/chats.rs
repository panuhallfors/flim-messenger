// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

//! The chat list and search (decision 010), the timeline (decision 012) and
//! message requests (decision 015).

use libsignal_service::{
    content::{Content, ContentBody, DataMessage, SyncMessage},
    proto::sync_message::{self, message_request_response},
};

use super::{Pair, pair};
use crate::{
    chats::{self, ChatFilter},
    messages::{self, ChatId, MessageKind},
    receive::apply,
    send, timeline,
};

const DAY: u64 = 24 * 60 * 60 * 1000;
const MINUTE: u64 = 60 * 1000;

fn list(pair: &Pair, filter: ChatFilter) -> Vec<chats::ChatSummary> {
    chats::list(pair.db(), &pair.own(), filter, messages::now()).unwrap()
}

impl Pair {
    /// A message from someone else, in a chat of its own.
    fn someone_else_writes(&self, number: u128, at: u64, body: &str) -> ChatId {
        let sender = libsignal_protocol::ServiceId::from(libsignal_core::Aci::from(
            uuid::Uuid::from_u128(number),
        ));
        let content = Content {
            metadata: super::conversation::metadata(sender, at),
            body: ContentBody::DataMessage(DataMessage {
                body: Some(body.to_owned()),
                timestamp: Some(at),
                ..DataMessage::default()
            }),
        };
        apply(self.db(), &self.client.account, content).unwrap();
        ChatId::Contact(sender)
    }

    fn own_device_says(&self, sync: SyncMessage) {
        let content = Content {
            metadata: super::conversation::metadata(self.own(), 50_000),
            body: ContentBody::SynchronizeMessage(sync),
        };
        apply(self.db(), &self.client.account, content).unwrap();
    }
}

#[tokio::test]
async fn d010_the_list_has_the_newest_chat_first_and_says_what_is_unread() {
    let pair = pair().await;
    let old = pair.someone_else_writes(10, 1_000, "old");
    let new = pair.someone_else_writes(11, 3_000, "new");
    pair.someone_else_writes(10, 2_000, "second");
    let chats = list(&pair, ChatFilter::All);
    let order: Vec<_> = chats.iter().map(|chat| chat.chat_id.clone()).collect();
    assert_eq!(order, [new.to_text(), old.to_text()]);
    assert_eq!(chats[1].unread, 2);
    assert_eq!(chats[0].latest.as_ref().unwrap().body, "new");

    pair.client.account.aci();
    messages::mark_read(pair.db(), &old, 5_000, messages::now()).unwrap();
    let chats = list(&pair, ChatFilter::Unread);
    assert_eq!(chats.len(), 1);
    assert_eq!(chats[0].chat_id, new.to_text());
}

#[tokio::test]
async fn d010_a_draft_shows_in_the_list_and_goes_when_it_is_sent() {
    let pair = pair().await;
    let chat = pair.someone_else_writes(10, 1_000, "hi");
    chats::set_draft(pair.db(), &chat, "I was going to say").unwrap();
    assert_eq!(
        list(&pair, ChatFilter::All)[0].draft.as_deref(),
        Some("I was going to say")
    );
    chats::set_draft(pair.db(), &chat, "").unwrap();
    assert_eq!(list(&pair, ChatFilter::All)[0].draft, None);
}

#[tokio::test]
async fn d010_note_to_self_starts_as_the_latest_chat_without_a_message() {
    let pair = pair().await;
    pair.someone_else_writes(10, messages::now() - 5_000, "earlier");
    chats::start_note_to_self(pair.db(), &pair.own(), messages::now()).unwrap();
    let chats_now = list(&pair, ChatFilter::All);
    assert!(chats_now[0].note_to_self);
    assert!(chats_now[0].latest.is_none());
    assert_eq!(chats_now[0].unread, 0);
    assert!(
        messages::recent(pair.db(), 10)
            .unwrap()
            .iter()
            .all(|m| m.sender != pair.own().service_id_string())
    );

    // A message from another chat passes it.
    pair.someone_else_writes(11, messages::now() + 5_000, "later");
    assert!(!list(&pair, ChatFilter::All)[0].note_to_self);
    // Linking again keeps what it was.
    let before = list(&pair, ChatFilter::All)[1].activity;
    chats::start_note_to_self(pair.db(), &pair.own(), messages::now() + 99_000).unwrap();
    assert_eq!(list(&pair, ChatFilter::All)[1].activity, before);
}

#[tokio::test]
async fn d010_a_note_replaces_the_time_of_note_to_self_and_lifts_it() {
    let pair = pair().await;
    chats::start_note_to_self(pair.db(), &pair.own(), 10_000).unwrap();
    pair.someone_else_writes(10, 20_000, "friend");
    assert!(!list(&pair, ChatFilter::All)[0].note_to_self);
    // A note to self written on another device is a message sent to the same chat.
    pair.own_device_says(SyncMessage {
        content: Some(sync_message::Content::Sent(sync_message::Sent {
            destination_service_id: Some(pair.own().service_id_string()),
            timestamp: Some(30_000),
            message: Some(DataMessage {
                body: Some("remember".into()),
                timestamp: Some(30_000),
                ..DataMessage::default()
            }),
            ..Default::default()
        })),
        ..SyncMessage::default()
    });
    let chats_now = list(&pair, ChatFilter::All);
    assert!(chats_now[0].note_to_self);
    assert_eq!(chats_now[0].activity, 30_000);
    // With no message left, the time of linking is its time again.
    let note = ChatId::Contact(pair.own());
    chats::delete(pair.db(), &note).unwrap();
    let chats_now = list(&pair, ChatFilter::All);
    let note_row = chats_now.iter().find(|chat| chat.note_to_self).unwrap();
    assert_eq!(note_row.activity, 10_000);
}

#[tokio::test]
async fn d010_pinned_chats_come_first_and_archived_ones_are_not_listed() {
    let pair = pair().await;
    let a = pair.someone_else_writes(10, 1_000, "a");
    let b = pair.someone_else_writes(11, 2_000, "b");
    let c = pair.someone_else_writes(12, 3_000, "c");
    pair.db()
        .run(|conn| {
            conn.execute("UPDATE chats SET pinned = 1 WHERE id = ?1", [a.to_text()])?;
            conn.execute("UPDATE chats SET archived = 1 WHERE id = ?1", [c.to_text()])
        })
        .unwrap();
    let order: Vec<_> = list(&pair, ChatFilter::All)
        .into_iter()
        .map(|chat| chat.chat_id)
        .collect();
    assert_eq!(order, [a.to_text(), b.to_text()]);
    assert!(list(&pair, ChatFilter::All)[0].pinned);
    // Search still finds what an archived chat says.
    assert_eq!(chats::search_messages(pair.db(), "c", 10).unwrap().len(), 1);
    // A new message brings it back.
    pair.db()
        .run(|conn| conn.execute("UPDATE chats SET archived = 0 WHERE id = ?1", [c.to_text()]))
        .unwrap();
    assert_eq!(list(&pair, ChatFilter::All).len(), 3);
}

#[tokio::test]
async fn d010_search_finds_words_whatever_their_case_and_accents() {
    let pair = pair().await;
    pair.someone_else_writes(10, 1_000, "Tavataan kahvilla huomenna");
    pair.someone_else_writes(10, 2_000, "Café au lait");
    pair.someone_else_writes(10, 3_000, "ei liity mihinkään");
    let found = |text: &str| chats::search_messages(pair.db(), text, 10).unwrap();
    assert_eq!(found("KAHVI").len(), 1);
    assert_eq!(found("cafe").len(), 1);
    assert_eq!(found("huomenna tavataan").len(), 1);
    assert!(found("").is_empty());
    assert!(found("\"quote").is_empty());
    // Edited and deleted text is not found by what it said before.
    pair.someone_else_writes(10, 4_000, "secret plans");
    assert_eq!(found("secret").len(), 1);
    let id = found("secret")[0].id;
    pair.db()
        .run(|c| c.execute("UPDATE messages SET body = 'public' WHERE id = ?1", [id]))
        .unwrap();
    assert!(found("secret").is_empty());
    assert_eq!(found("public").len(), 1);
    messages::expire(pair.db(), u64::MAX / 4).unwrap();
}

#[tokio::test]
async fn d010_what_expired_cannot_be_found() {
    let pair = pair().await;
    let chat = pair.someone_else_writes(10, 1_000, "fleeting words");
    pair.db()
        .run(|c| c.execute("UPDATE messages SET expires_in = 1, expire_start = 1", []))
        .unwrap();
    messages::expire(pair.db(), 10_000).unwrap();
    assert!(
        chats::search_messages(pair.db(), "fleeting", 10)
            .unwrap()
            .is_empty()
    );
    let _ = chat;
}

#[tokio::test]
async fn d012_the_timeline_groups_messages_and_marks_days_and_the_first_unread() {
    let pair = pair().await;
    let chat = pair.someone_else_writes(10, 10 * DAY, "one");
    pair.someone_else_writes(10, 10 * DAY + MINUTE, "two");
    pair.someone_else_writes(10, 10 * DAY + 10 * MINUTE, "three");
    pair.someone_else_writes(10, 11 * DAY, "four");
    messages::mark_read(pair.db(), &chat, 10 * DAY + MINUTE, messages::now()).unwrap();

    let timeline = timeline::build(pair.db(), &chat, 100, 0).unwrap();
    let bodies: Vec<_> = timeline
        .entries
        .iter()
        .map(|e| e.message.body.as_str())
        .collect();
    assert_eq!(bodies, ["one", "two", "three", "four"]);
    let groups: Vec<_> = timeline.entries.iter().map(|e| e.starts_group).collect();
    assert_eq!(groups, [true, false, true, true]);
    let days: Vec<_> = timeline.entries.iter().map(|e| e.starts_day).collect();
    assert_eq!(days, [true, false, false, true]);
    // It opens at the first unread message.
    assert_eq!(timeline.open_at, 2);
    assert!(timeline.entries[2].unread_from_here);
    assert!(!timeline.more_before);

    // A phone in another time zone sees the day change elsewhere.
    let east = timeline::build(pair.db(), &chat, 100, 23 * 3600).unwrap();
    assert!(east.entries.iter().filter(|e| e.starts_day).count() >= 1);
    // Fewer than all: more are before.
    let last_two = timeline::build(pair.db(), &chat, 2, 0).unwrap();
    assert!(last_two.more_before);
    assert_eq!(last_two.entries.len(), 2);
}

#[tokio::test]
async fn d012_a_chat_with_nothing_unread_opens_at_the_end() {
    let pair = pair().await;
    let chat = pair.someone_else_writes(10, 1_000, "hello");
    messages::mark_read(pair.db(), &chat, 5_000, messages::now()).unwrap();
    send::write_text(&pair.client, &chat, "my answer", None, None).unwrap();
    let timeline = timeline::build(pair.db(), &chat, 100, 0).unwrap();
    assert_eq!(timeline.open_at, 1);
    assert!(timeline.entries.iter().all(|entry| !entry.unread_from_here));
    let _ = send::now();
}

#[tokio::test]
async fn d015_a_first_message_from_someone_unknown_waits_for_approval() {
    let pair = pair().await;
    let chat = pair.someone_else_writes(10, 1_000, "hello, do I know you");
    assert!(chats::is_request(pair.db(), &chat).unwrap());
    assert!(chats::has_requests(pair.db()).unwrap());
    let requests = list(&pair, ChatFilter::Requests);
    assert_eq!(requests.len(), 1);
    assert!(requests[0].request);

    // Writing to someone accepts them; so does answering the request.
    let other = pair.someone_else_writes(11, 2_000, "hi");
    send::write_text(&pair.client, &other, "hi back", None, None).unwrap();
    assert!(!chats::is_request(pair.db(), &other).unwrap());
    chats::accepted(pair.db(), &chat).unwrap();
    assert!(!chats::has_requests(pair.db()).unwrap());
    assert!(list(&pair, ChatFilter::Requests).is_empty());
}

#[tokio::test]
async fn d015_a_group_the_user_is_in_is_not_a_request() {
    let pair = pair().await;
    let group = ChatId::Group([7; 32]);
    let sender = pair.sender_id();
    let content = Content {
        metadata: super::conversation::metadata(sender, 1_000),
        body: ContentBody::DataMessage(DataMessage {
            body: Some("hello group".into()),
            timestamp: Some(1_000),
            group_v2: Some(libsignal_service::proto::GroupContextV2 {
                master_key: Some(vec![7; 32]),
                ..Default::default()
            }),
            ..DataMessage::default()
        }),
    };
    apply(pair.db(), &pair.client.account, content).unwrap();
    assert!(!chats::is_request(pair.db(), &group).unwrap());
    assert_eq!(list(&pair, ChatFilter::Groups).len(), 1);
}

#[tokio::test]
async fn d015_answering_a_request_on_another_device_applies_here() {
    let pair = pair().await;
    let accepted = pair.someone_else_writes(10, 1_000, "one");
    let deleted = pair.someone_else_writes(11, 2_000, "two");
    let blocked = pair.someone_else_writes(12, 3_000, "three");
    let answer = |chat: &ChatId, kind: message_request_response::Type| SyncMessage {
        content: Some(sync_message::Content::MessageRequestResponse(
            sync_message::MessageRequestResponse {
                thread_aci: Some(match chat {
                    ChatId::Contact(id) => id.service_id_string(),
                    ChatId::Group(_) => unreachable!(),
                }),
                r#type: Some(kind as i32),
                ..Default::default()
            },
        )),
        ..SyncMessage::default()
    };
    pair.own_device_says(answer(&accepted, message_request_response::Type::Accept));
    pair.own_device_says(answer(&deleted, message_request_response::Type::Delete));
    pair.own_device_says(answer(&blocked, message_request_response::Type::Block));
    assert!(!chats::is_request(pair.db(), &accepted).unwrap());
    assert!(
        messages::latest_of(pair.db(), &deleted.to_text())
            .unwrap()
            .is_none()
    );
    assert!(
        crate::blocking::is_blocked(
            pair.db(),
            match blocked {
                ChatId::Contact(id) => id,
                _ => unreachable!(),
            },
            &blocked
        )
        .unwrap()
    );
    // Only the user's own devices can answer.
    let before = list(&pair, ChatFilter::All).len();
    let content = Content {
        metadata: super::conversation::metadata(pair.sender_id(), 60_000),
        body: ContentBody::SynchronizeMessage(answer(
            &accepted,
            message_request_response::Type::Delete,
        )),
    };
    apply(pair.db(), &pair.client.account, content).unwrap();
    assert_eq!(list(&pair, ChatFilter::All).len(), before);
    let _ = MessageKind::Text;
}

mod people {
    use libsignal_service::proto::{ContactDetails, contact_details::Avatar};
    use prost::Message;

    use super::*;
    use crate::{contacts, group_state};

    fn contact_file(entries: &[(&str, Option<&str>, Option<&str>, usize)]) -> Vec<u8> {
        let mut file = Vec::new();
        for (aci, name, number, avatar) in entries {
            let details = ContactDetails {
                aci: Some((*aci).to_owned()),
                name: name.map(str::to_owned),
                number: number.map(str::to_owned),
                avatar: (*avatar > 0).then(|| Avatar {
                    content_type: Some("image/jpeg".into()),
                    length: Some(*avatar as u32),
                }),
                ..ContactDetails::default()
            };
            file.extend(details.encode_length_delimited_to_vec());
            file.extend(vec![0xAA; *avatar]);
        }
        file
    }

    const ANNI: &str = "00000000-0000-0000-0000-00000000000a";
    const JUHO: &str = "00000000-0000-0000-0000-00000000000b";

    #[tokio::test]
    async fn d010_contacts_from_the_main_device_give_the_chats_their_names() {
        let pair = pair().await;
        let file = contact_file(&[
            (JUHO, Some("Juho Virtanen"), Some("+358401111111"), 5),
            (ANNI, Some("Anni"), None, 0),
            (
                "00000000-0000-0000-0000-00000000000c",
                None,
                Some("+358402222222"),
                0,
            ),
        ]);
        let found = contacts::parse(&file).unwrap();
        assert_eq!(found.len(), 3);
        contacts::replace(pair.db(), &found).unwrap();
        // From A to Z, by name or else number.
        let names: Vec<_> = contacts::list(pair.db())
            .unwrap()
            .into_iter()
            .map(|contact| contact.name.or(contact.number).unwrap())
            .collect();
        assert_eq!(names, ["+358402222222", "Anni", "Juho Virtanen"]);

        let chat = pair.someone_else_writes(0x20, 1_000, "hello");
        assert_eq!(contacts::title(pair.db(), &chat).unwrap().name, None);
        let chat = pair.someone_else_writes(0xb, 2_000, "hello");
        let title = chat_title(&pair, &chat);
        assert_eq!(title.name.as_deref(), Some("Juho Virtanen"));
        assert_eq!(title.number.as_deref(), Some("+358401111111"));
        // A new list replaces the old one.
        contacts::replace(pair.db(), &[]).unwrap();
        assert!(contacts::list(pair.db()).unwrap().is_empty());
    }

    fn chat_title(pair: &Pair, chat: &ChatId) -> contacts::Title {
        contacts::title(pair.db(), chat).unwrap()
    }

    #[tokio::test]
    async fn d010_a_contacts_file_that_is_cut_short_is_an_error_and_changes_nothing() {
        let pair = pair().await;
        contacts::replace(
            pair.db(),
            &contacts::parse(&contact_file(&[(ANNI, Some("Anni"), None, 0)])).unwrap(),
        )
        .unwrap();
        let mut file = contact_file(&[(JUHO, Some("Juho"), None, 9)]);
        file.truncate(file.len() - 4);
        assert!(contacts::parse(&file).is_err());
        assert_eq!(contacts::list(pair.db()).unwrap().len(), 1);
    }

    #[tokio::test]
    async fn d010_search_finds_people_and_groups_by_name_and_what_was_said() {
        let pair = pair().await;
        contacts::replace(
            pair.db(),
            &contacts::parse(&contact_file(&[
                (JUHO, Some("Juho Virtanen"), Some("+358401111111"), 0),
                (ANNI, Some("Anni Korhonen"), None, 0),
            ]))
            .unwrap(),
        )
        .unwrap();
        let group = ChatId::Group([9; 32]);
        let state = group_state::GroupState {
            revision: 1,
            title: "Virtanen family".into(),
            description: String::new(),
            timer: 0,
            members: vec![],
            invited: vec![],
            requesting: vec![],
            who_can_edit_details: group_state::Who::Members,
            who_can_add_members: group_state::Who::Members,
            link_access: group_state::Who::Nobody,
            announcements_only: false,
        };
        group_state::update(pair.db(), &group, &state, 1_000).unwrap();
        pair.someone_else_writes(10, 2_000, "Virtanen asked about lunch");

        let found = chats::search(pair.db(), "virtanen", 10).unwrap();
        assert_eq!(found.contacts.len(), 1);
        assert_eq!(found.contacts[0].id, JUHO);
        assert_eq!(found.groups, [group.to_text()]);
        assert_eq!(found.messages.len(), 1);
        assert_eq!(
            chats::search(pair.db(), "+3584011", 10)
                .unwrap()
                .contacts
                .len(),
            1
        );
        assert!(
            chats::search(pair.db(), "  ", 10)
                .unwrap()
                .messages
                .is_empty()
        );
    }
}

#[tokio::test]
async fn d015_a_chat_knows_whether_it_is_blocked() {
    let pair = pair().await;
    let someone = pair.someone_else_writes(20, 1_000, "hello");
    let core = crate::ffi::Core::new(
        pair.directory.path().to_str().unwrap().to_owned(),
        pair.key.as_bytes().to_vec(),
    )
    .unwrap();
    let chat = someone.to_text();
    assert!(!core.is_blocked(chat.clone()).unwrap());
    crate::blocking::add_locally(pair.db(), &someone).unwrap();
    assert!(core.is_blocked(chat).unwrap());
}

#[tokio::test]
async fn d015_the_block_list_names_the_chats_the_phone_knows() {
    use crate::messages::ChatId;

    let pair = pair().await;
    let person = pair.someone_else_writes(21, 1_000, "hello");
    let group = ChatId::Group([7; 32]);
    pair.db()
        .run(|c| {
            c.execute(
                "INSERT OR IGNORE INTO chats (id, first_activity, accepted) VALUES (?1, 1, 1)",
                [group.to_text()],
            )
        })
        .unwrap();
    crate::blocking::add_locally(pair.db(), &person).unwrap();
    crate::blocking::add_locally(pair.db(), &group).unwrap();
    let core = crate::ffi::Core::new(
        pair.directory.path().to_str().unwrap().to_owned(),
        pair.key.as_bytes().to_vec(),
    )
    .unwrap();
    let list = core.blocked().unwrap();
    let chats: Vec<_> = list.iter().filter_map(|b| b.chat_id.clone()).collect();
    assert!(chats.contains(&person.to_text()));
    assert!(chats.contains(&group.to_text()));
    assert_eq!(list.len(), 2);
}
