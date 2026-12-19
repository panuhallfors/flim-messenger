// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

//! What a group is and what each member may do in it (decision 014).

use libsignal_service::{
    content::{Content, ContentBody, DataMessage},
    proto::GroupContextV2,
};

use super::{Pair, pair};
use crate::{
    conversation::ChatEvent,
    group_state::{self, GroupChange, GroupState, Member, Who, changes, permissions},
    messages::{self, ChatId, MessageKind},
    receive::apply,
};

fn member(id: &str, admin: bool) -> Member {
    Member {
        id: id.to_owned(),
        admin,
    }
}

fn group(revision: u32) -> GroupState {
    GroupState {
        revision,
        title: "Friends".into(),
        description: String::new(),
        timer: 0,
        members: vec![member("anni", true), member("juho", false)],
        invited: vec![],
        requesting: vec![],
        who_can_edit_details: Who::Members,
        who_can_add_members: Who::Members,
        link_access: Who::Nobody,
        announcements_only: false,
    }
}

fn stale(pair: &Pair) -> Vec<String> {
    group_state::stale(pair.db())
        .unwrap()
        .iter()
        .map(ChatId::to_text)
        .collect()
}

fn lines(pair: &Pair, chat: &ChatId) -> Vec<GroupChange> {
    let mut found: Vec<_> = messages::recent(pair.db(), 50)
        .unwrap()
        .into_iter()
        .filter(|message| message.chat_id == chat.to_text() && message.kind == MessageKind::Event)
        .map(|message| (message.sent_at, ChatEvent::from_text(&message.body)))
        .collect();
    found.sort_by_key(|(at, _)| *at);
    found
        .into_iter()
        .filter_map(|(_, event)| match event {
            Some(ChatEvent::GroupChanged { change }) => Some(change),
            _ => None,
        })
        .collect()
}

#[test]
fn d014_each_change_between_two_states_is_named() {
    let old = group(1);
    let mut new = group(2);
    new.members.push(member("sara", false));
    new.members.retain(|m| m.id != "juho");
    new.members[0].admin = false;
    new.members.push(member("kai", true));
    new.title = "Old friends".into();
    new.timer = 3_600;
    new.announcements_only = true;
    new.invited.push("mia".into());
    new.requesting.push("otto".into());
    assert_eq!(
        changes(&old, &new),
        [
            GroupChange::NoLongerAdmin { id: "anni".into() },
            GroupChange::Added { id: "sara".into() },
            GroupChange::Added { id: "kai".into() },
            GroupChange::Left { id: "juho".into() },
            GroupChange::Invited { id: "mia".into() },
            GroupChange::RequestedToJoin { id: "otto".into() },
            GroupChange::Renamed {
                title: "Old friends".into()
            },
            GroupChange::TimerChanged { seconds: 3_600 },
            GroupChange::AnnouncementsOnly { on: true },
        ]
    );
    // Someone who was invited and is now in has joined.
    let mut before = group(1);
    before.invited.push("sara".into());
    let mut after = group(2);
    after.members.push(member("sara", false));
    assert_eq!(
        changes(&before, &after),
        [GroupChange::Joined { id: "sara".into() }]
    );
    assert!(changes(&old, &old).is_empty());
}

#[tokio::test]
async fn d014_a_new_state_adds_a_quiet_line_for_each_change_and_only_once() {
    let pair = pair().await;
    let chat = ChatId::Group([5; 32]);
    // The first state is not a change.
    assert!(
        group_state::update(pair.db(), &chat, &group(1), 1_000)
            .unwrap()
            .is_empty()
    );
    let mut next = group(2);
    next.members.push(member("sara", false));
    next.title = "More friends".into();
    assert_eq!(
        group_state::update(pair.db(), &chat, &next, 2_000)
            .unwrap()
            .len(),
        2
    );
    assert_eq!(
        lines(&pair, &chat),
        [
            GroupChange::Added { id: "sara".into() },
            GroupChange::Renamed {
                title: "More friends".into()
            }
        ]
    );
    // The same revision again, or an older one, adds nothing and replaces nothing.
    assert!(
        group_state::update(pair.db(), &chat, &next, 3_000)
            .unwrap()
            .is_empty()
    );
    assert!(
        group_state::update(pair.db(), &chat, &group(1), 3_000)
            .unwrap()
            .is_empty()
    );
    assert_eq!(lines(&pair, &chat).len(), 2);
    assert_eq!(
        group_state::load(pair.db(), &chat).unwrap().unwrap().title,
        "More friends"
    );
}

#[tokio::test]
async fn d014_a_message_naming_a_newer_revision_makes_the_group_stale() {
    let pair = pair().await;
    let chat = ChatId::Group([6; 32]);
    let send = |at: u64, revision: u32| {
        apply(
            pair.db(),
            &pair.client.account,
            Content {
                metadata: super::conversation::metadata(pair.sender_id(), at),
                body: ContentBody::DataMessage(DataMessage {
                    body: Some("hi".into()),
                    timestamp: Some(at),
                    group_v2: Some(GroupContextV2 {
                        master_key: Some(vec![6; 32]),
                        revision: Some(revision),
                        ..Default::default()
                    }),
                    ..DataMessage::default()
                }),
            },
        )
        .unwrap();
    };
    send(1_000, 3);
    // Never fetched: stale.
    assert_eq!(stale(&pair), [chat.to_text()]);
    group_state::update(pair.db(), &chat, &group(3), 2_000).unwrap();
    assert!(stale(&pair).is_empty());
    send(3_000, 3);
    assert!(stale(&pair).is_empty());
    send(4_000, 5);
    assert_eq!(stale(&pair), [chat.to_text()]);
}

#[test]
fn d014_a_member_is_offered_only_what_the_rules_allow() {
    let mut state = group(1);
    state.who_can_edit_details = Who::Admins;
    state.who_can_add_members = Who::Members;
    let admin = permissions(&state, "anni");
    assert!(
        admin.is_admin
            && admin.can_edit_details
            && admin.can_add_members
            && admin.can_manage_members
    );
    let plain = permissions(&state, "juho");
    assert!(plain.is_member && !plain.is_admin);
    assert!(plain.can_send && plain.can_add_members && plain.can_leave);
    assert!(!plain.can_edit_details && !plain.can_manage_members && !plain.can_manage_link);
    let outsider = permissions(&state, "stranger");
    assert!(
        !outsider.is_member
            && !outsider.can_send
            && !outsider.can_add_members
            && !outsider.can_leave
    );
}

#[test]
fn d014_where_only_admins_may_write_others_cannot_send() {
    let mut state = group(1);
    state.announcements_only = true;
    assert!(permissions(&state, "anni").can_send);
    assert!(!permissions(&state, "juho").can_send);
}

#[test]
fn d014_the_last_admin_must_choose_a_new_one_before_leaving() {
    let state = group(1);
    assert!(permissions(&state, "anni").must_pick_admin_before_leaving);
    assert!(!permissions(&state, "juho").must_pick_admin_before_leaving);
    let mut alone = group(1);
    alone.members = vec![member("anni", true)];
    assert!(!permissions(&alone, "anni").must_pick_admin_before_leaving);
    let mut two = group(1);
    two.members[1].admin = true;
    assert!(!permissions(&two, "anni").must_pick_admin_before_leaving);
}

#[test]
fn d014_a_link_nobody_may_use_is_not_offered_and_unknown_rules_ask_for_an_admin() {
    use libsignal_service::groups_v2::AccessRequired;
    assert_eq!(Who::from(AccessRequired::Unsatisfiable), Who::Nobody);
    assert_eq!(Who::from(AccessRequired::Unknown), Who::Admins);
    assert_eq!(Who::from(AccessRequired::Any), Who::Anyone);
}

#[test]
fn d014_a_group_line_keeps_its_change() {
    for change in [
        GroupChange::Added { id: "a".into() },
        GroupChange::Renamed {
            title: "a: b".into(),
        },
        GroupChange::TimerChanged { seconds: 60 },
        GroupChange::AnnouncementsOnly { on: false },
        GroupChange::DescriptionChanged,
    ] {
        let text = ChatEvent::GroupChanged {
            change: change.clone(),
        }
        .to_text();
        assert_eq!(
            ChatEvent::from_text(&text),
            Some(ChatEvent::GroupChanged { change })
        );
    }
}

#[tokio::test]
async fn d014_nothing_is_written_to_a_group_the_user_may_not_write_to() {
    let pair = pair().await;
    let chat = ChatId::Group([8; 32]);
    let own = pair.own().service_id_string();
    let mut state = group(1);
    state.members.push(member(&own, false));
    state.announcements_only = true;
    group_state::update(pair.db(), &chat, &state, 1_000).unwrap();
    assert!(crate::send::write_text(&pair.client, &chat, "hello", None, None).is_err());
    // Made an admin, the user may.
    let mut admin = state.clone();
    admin.revision = 2;
    admin.members.last_mut().unwrap().admin = true;
    group_state::update(pair.db(), &chat, &admin, 2_000).unwrap();
    assert!(crate::send::write_text(&pair.client, &chat, "hello", None, None).is_ok());
    // And one that has left may not write.
    let mut left = admin.clone();
    left.revision = 3;
    left.members.pop();
    group_state::update(pair.db(), &chat, &left, 3_000).unwrap();
    assert!(crate::send::write_text(&pair.client, &chat, "again", None, None).is_err());
}
