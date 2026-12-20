// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

//! Changing groups (decision 014): what each change looks like before it is
//! sent, and that the group's rules stop an action before anything is sent.
//! What Signal's servers answer is not tested here, since that needs live
//! test accounts (decision 003).

use libsignal_core::Aci;
use libsignal_protocol::ServiceId;
use libsignal_service::{
    configuration::{ServiceConfiguration, SignalServers},
    groups_v2::{Group, GroupOperations, Member, PendingMember, RequestingMember, Role},
};
use uuid::Uuid;
use zkgroup::{
    groups::{GroupMasterKey, GroupSecretParams},
    profiles::ProfileKey,
};

use super::pair;
use crate::{
    Error,
    group_edit::{self, Edit, actions_for},
    group_state::{self, GroupState, Who},
    messages::ChatId,
};

fn aci(n: u128) -> Aci {
    Aci::from(Uuid::from_u128(n))
}

fn text(n: u128) -> String {
    ServiceId::from(aci(n)).service_id_string()
}

fn member(n: u128, role: Role) -> Member {
    Member {
        aci: aci(n),
        role,
        profile_key: ProfileKey::create([n as u8; 32]),
        joined_at_version: 1,
        label: None,
        label_emoji: None,
    }
}

/// Anni (1) is the admin, Juho (2) a member, 3 is invited and 4 has asked.
fn group() -> Group {
    Group {
        title: "Friends".into(),
        avatar: String::new(),
        disappearing_messages_timer: None,
        access_control: None,
        version: 3,
        members: vec![member(1, Role::Administrator), member(2, Role::Default)],
        members_pending_profile_key: vec![PendingMember {
            address: ServiceId::from(aci(3)),
            role: Role::Default,
            added_by_aci: aci(1),
            timestamp: 0,
        }],
        members_pending_admin_approval: vec![RequestingMember {
            aci: aci(4),
            profile_key: ProfileKey::create([4; 32]),
            timestamp: 0,
        }],
        invite_link_password: Vec::new(),
        description_text: None,
        announcements_only: false,
        members_banned: Vec::new(),
        terminated: false,
    }
}

fn ops() -> GroupOperations {
    GroupOperations::new(GroupSecretParams::derive_from_master_key(
        GroupMasterKey::new([9; 32]),
    ))
}

fn build(
    group: &Group,
    edit: &Edit,
) -> crate::Result<libsignal_service::proto::group_change::Actions> {
    let params = ServiceConfiguration::from(SignalServers::Production).zkgroup_server_public_params;
    actions_for(&ops(), group, aci(1), &params, edit)
}

#[test]
fn d014_each_change_is_built_on_top_of_the_next_revision() {
    let g = group();
    for edit in [
        Edit::Title("New".into()),
        Edit::Description("About".into()),
        Edit::Picture("key".into()),
        Edit::Timer(3600),
        Edit::AnnouncementsOnly(true),
        Edit::WhoCanEditDetails(Who::Admins),
        Edit::WhoCanAddMembers(Who::Admins),
    ] {
        let actions = build(&g, &edit).unwrap();
        assert_eq!(actions.version, 4);
    }
    let title = build(&g, &Edit::Title("New".into())).unwrap();
    assert!(title.modify_title.is_some() && title.modify_description.is_none());
    let timer = build(&g, &Edit::Timer(0)).unwrap();
    assert!(timer.modify_disappearing_message_timer.is_some());
    let announce = build(&g, &Edit::AnnouncementsOnly(true)).unwrap();
    assert!(
        announce
            .modify_announcements_only
            .unwrap()
            .announcements_only
    );
}

#[test]
fn d014_removing_someone_depends_on_where_they_are() {
    let g = group();
    let member = build(&g, &Edit::Remove(text(2))).unwrap();
    assert_eq!(member.delete_members.len(), 1);
    let invited = build(&g, &Edit::Remove(text(3))).unwrap();
    assert_eq!(invited.delete_members_pending_profile_key.len(), 1);
    assert!(invited.delete_members.is_empty());
    let asked = build(&g, &Edit::Remove(text(4))).unwrap();
    assert_eq!(asked.delete_members_pending_admin_approval.len(), 1);
    assert!(matches!(
        build(&g, &Edit::Remove(text(9))),
        Err(Error::Invalid(_))
    ));
}

#[test]
fn d014_a_role_is_changed_only_for_a_member_and_a_request_is_answered_only_if_there_is_one() {
    let g = group();
    assert_eq!(
        build(
            &g,
            &Edit::Role {
                id: text(2),
                admin: true
            }
        )
        .unwrap()
        .modify_member_roles
        .len(),
        1
    );
    assert!(
        build(
            &g,
            &Edit::Role {
                id: text(3),
                admin: true
            }
        )
        .is_err()
    );
    assert_eq!(
        build(&g, &Edit::Approve(text(4)))
            .unwrap()
            .promote_members_pending_admin_approval
            .len(),
        1
    );
    assert!(build(&g, &Edit::Approve(text(2))).is_err());
    assert_eq!(
        build(&g, &Edit::Deny(text(4)))
            .unwrap()
            .delete_members_pending_admin_approval
            .len(),
        1
    );
}

#[test]
fn d014_the_link_gets_a_password_the_first_time_it_is_turned_on_and_a_new_one_when_reset() {
    let mut g = group();
    let on = build(&g, &Edit::LinkAccess(Who::Admins)).unwrap();
    assert!(on.modify_add_from_invite_link_access.is_some());
    assert_eq!(
        on.modify_invite_link_password
            .unwrap()
            .invite_link_password
            .len(),
        16
    );

    g.invite_link_password = vec![1; 16];
    let again = build(&g, &Edit::LinkAccess(Who::Anyone)).unwrap();
    assert!(again.modify_invite_link_password.is_none());
    let off = build(&g, &Edit::LinkAccess(Who::Nobody)).unwrap();
    assert!(off.modify_invite_link_password.is_none());
    let reset = build(&g, &Edit::NewLinkPassword).unwrap();
    assert_ne!(
        reset
            .modify_invite_link_password
            .unwrap()
            .invite_link_password,
        vec![1; 16]
    );
}

fn state(own_is_admin: bool) -> GroupState {
    let me = |admin| group_state::Member { id: text(1), admin };
    GroupState {
        revision: 3,
        title: "Friends".into(),
        description: String::new(),
        timer: 0,
        members: vec![
            me(own_is_admin),
            group_state::Member {
                id: text(2),
                admin: !own_is_admin,
            },
        ],
        invited: vec![],
        requesting: vec![],
        who_can_edit_details: Who::Admins,
        who_can_add_members: Who::Admins,
        link_access: Who::Nobody,
        announcements_only: false,
    }
}

#[tokio::test]
async fn d014_nothing_is_sent_that_the_groups_rules_do_not_allow() {
    let mut pair = pair().await;
    // The pair's own account is uuid 1.
    let chat = ChatId::Group([7; 32]);
    group_state::update(pair.db(), &chat, &state(false), 1).unwrap();
    let client = &mut pair.client;

    assert!(matches!(
        group_edit::set_title(client, &chat, "Mine").await,
        Err(Error::NotAllowed)
    ));
    assert!(matches!(
        group_edit::set_description(client, &chat, "x").await,
        Err(Error::NotAllowed)
    ));
    assert!(matches!(
        group_edit::set_picture(client, &chat, None).await,
        Err(Error::NotAllowed)
    ));
    assert!(matches!(
        group_edit::set_timer(client, &chat, 60).await,
        Err(Error::NotAllowed)
    ));
    assert!(matches!(
        group_edit::add_members(client, &chat, &[text(5)]).await,
        Err(Error::NotAllowed)
    ));
    assert!(matches!(
        group_edit::remove(client, &chat, &text(2)).await,
        Err(Error::NotAllowed)
    ));
    assert!(matches!(
        group_edit::set_admin(client, &chat, &text(2), false).await,
        Err(Error::NotAllowed)
    ));
    assert!(matches!(
        group_edit::set_link(client, &chat, Who::Admins).await,
        Err(Error::NotAllowed)
    ));
    assert!(matches!(
        group_edit::reset_link(client, &chat).await,
        Err(Error::NotAllowed)
    ));
    assert!(matches!(
        group_edit::approve(client, &chat, &text(4)).await,
        Err(Error::NotAllowed)
    ));
    assert!(matches!(
        group_edit::set_announcements_only(client, &chat, true).await,
        Err(Error::NotAllowed)
    ));
    assert!(matches!(
        group_edit::set_who_can_add_members(client, &chat, Who::Admins).await,
        Err(Error::NotAllowed)
    ));
}

#[tokio::test]
async fn d014_the_last_admin_cannot_leave_and_an_outsider_cannot_do_anything() {
    let mut pair = pair().await;
    let chat = ChatId::Group([7; 32]);
    group_state::update(pair.db(), &chat, &state(true), 1).unwrap();
    assert!(matches!(
        group_edit::leave(&mut pair.client, &chat).await,
        Err(Error::NotAllowed)
    ));
    // Nobody removes themselves that way either.
    assert!(matches!(
        group_edit::remove(&mut pair.client, &chat, &text(1)).await,
        Err(Error::NotAllowed)
    ));

    let elsewhere = ChatId::Group([8; 32]);
    assert!(matches!(
        group_edit::set_title(&mut pair.client, &elsewhere, "x").await,
        Err(Error::UnknownChat)
    ));
    let person = pair.chat();
    assert!(matches!(
        group_edit::set_title(&mut pair.client, &person, "x").await,
        Err(Error::UnknownChat)
    ));
}

#[tokio::test]
async fn d014_text_that_signal_would_refuse_is_refused_here_first() {
    let mut pair = pair().await;
    let chat = ChatId::Group([7; 32]);
    group_state::update(pair.db(), &chat, &state(true), 1).unwrap();
    assert!(matches!(
        group_edit::set_title(&mut pair.client, &chat, "  ").await,
        Err(Error::Invalid(_))
    ));
    assert!(matches!(
        group_edit::set_title(&mut pair.client, &chat, &"x".repeat(33)).await,
        Err(Error::Invalid(_))
    ));
    assert!(matches!(
        group_edit::set_description(&mut pair.client, &chat, &"x".repeat(481)).await,
        Err(Error::Invalid(_))
    ));
}
