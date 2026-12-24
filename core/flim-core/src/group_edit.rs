// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

//! Making and changing groups (decision 014). A change is built from the
//! group's newest state and sent to Signal, which signs it and keeps it. The
//! members hear of it from a message that carries the signed change. What the
//! user may do is decided by the group's rules before anything is sent.

use libsignal_core::Aci;
use libsignal_protocol::ServiceId;
use libsignal_service::{
    content::{ContentBody, DataMessage, GroupContextV2},
    groups_v2::{
        AccessControl, AccessRequired, GroupInviteLink, GroupMemberCandidate, GroupOperations,
        Role, Timer,
    },
    proto::group_change::Actions,
    push_service::ServiceError,
    sender::MessageSenderError,
};
use prost::Message;
use rand::RngCore;
use zkgroup::{
    ServerPublicParams,
    groups::{GroupMasterKey, GroupSecretParams},
    profiles::{ExpiringProfileKeyCredential, ProfileKey},
};

use crate::{
    Error, Result,
    client::Client,
    group_state::{self, GroupState, Who},
    groups::{self, MasterKey},
    messages::{ChatId, now},
};

/// What the user chose for a new group.
#[derive(Clone, uniffi::Record)]
pub struct NewGroup {
    pub title: String,
    pub description: String,
    /// A picture file's bytes.
    pub picture: Option<Vec<u8>>,
    /// The people to add, as account identifiers.
    pub members: Vec<String>,
    /// Disappearing messages in seconds, 0 for off.
    pub timer: u32,
}

/// A group that was made, and those who could only be invited.
#[derive(Clone, uniffi::Record)]
pub struct CreatedGroup {
    pub chat_id: String,
    /// Added only as invitations: Flim has not seen their profile key.
    pub invited: Vec<String>,
}

/// What came of adding several people.
#[derive(Clone, Default, uniffi::Record)]
pub struct AddedMembers {
    /// Added only as invitations: Flim has not seen their profile key.
    pub invited: Vec<String>,
    /// Not added, because a change failed. The people before them were added.
    pub left: Vec<String>,
}

/// What the link of a group shows before joining.
#[derive(Clone, uniffi::Record)]
pub struct JoinInfo {
    pub title: String,
    pub description: String,
    pub member_count: u32,
    /// Joining needs an admin's approval.
    pub needs_approval: bool,
    /// The user has already asked and waits.
    pub waiting: bool,
}

#[derive(Clone, uniffi::Enum)]
pub enum Joined {
    /// The user is a member now.
    Member { chat_id: String },
    /// An admin has to approve.
    Asked,
}

const MOST_TITLE: usize = 32;
const MOST_DESCRIPTION: usize = 480;

fn secret_params(key: &MasterKey) -> GroupSecretParams {
    GroupSecretParams::derive_from_master_key(GroupMasterKey::new(*key))
}

fn aci_of(id: &str) -> Result<Aci> {
    match ServiceId::parse_from_service_id_string(id) {
        Some(ServiceId::Aci(aci)) => Ok(aci),
        _ => Err(Error::Invalid("not an account")),
    }
}

fn key_of(chat: &ChatId) -> Result<MasterKey> {
    match chat {
        ChatId::Group(key) => Ok(*key),
        ChatId::Contact(_) => Err(Error::Invalid("not a group")),
    }
}

fn required(who: Who) -> AccessRequired {
    match who {
        Who::Anyone => AccessRequired::Any,
        Who::Members => AccessRequired::Member,
        Who::Admins => AccessRequired::Administrator,
        Who::Nobody => AccessRequired::Unsatisfiable,
    }
}

/// A person's credential for adding them to a group: the proof Signal asks for
/// that this is their profile key.
async fn credential(
    client: &mut Client,
    aci: Aci,
    key: [u8; 32],
    params: &ServerPublicParams,
) -> Result<ExpiringProfileKeyCredential> {
    Ok(client
        .identified_socket()
        .await?
        .retrieve_expiring_profile_key_credential(
            &mut rand::rng(),
            aci,
            ProfileKey::create(key),
            params,
        )
        .await?)
}

/// What the user may do, from the group's rules, or `NotAllowed`.
fn permitted(
    client: &Client,
    chat: &ChatId,
    allowed: impl Fn(&group_state::Permissions) -> bool,
) -> Result<()> {
    let state = group_state::load(&client.db, chat)?.ok_or(Error::UnknownChat)?;
    let own = client.own_service_id().service_id_string();
    if allowed(&group_state::permissions(&state, &own)) {
        Ok(())
    } else {
        Err(Error::NotAllowed)
    }
}

fn check_text(text: &str, most: usize, may_be_empty: bool) -> Result<()> {
    if (text.trim().is_empty() && !may_be_empty) || text.chars().count() > most {
        return Err(Error::Invalid("text of a group"));
    }
    Ok(())
}

/// Tells the members, and those invited, that the group changed, with the
/// signed change if there is one (a member who misses it reads the group).
async fn announce(
    client: &mut Client,
    key: &MasterKey,
    revision: u32,
    change: Option<Vec<u8>>,
    to: Vec<ServiceId>,
) -> Result<()> {
    let own = client.own_service_id();
    let recipients: Vec<_> = to
        .into_iter()
        .filter(|id| *id != own)
        .map(|id| (id, None, false))
        .collect();
    if recipients.is_empty() {
        return Ok(());
    }
    let message = DataMessage {
        group_v2: Some(GroupContextV2 {
            master_key: Some(key.to_vec()),
            revision: Some(revision),
            group_change: change,
        }),
        timestamp: Some(now()),
        required_protocol_version: Some(0),
        profile_key: Some(client.account.profile_key.to_vec()),
        ..DataMessage::default()
    };
    let timestamp = now();
    let mut sender = client.sender().await?;
    sender.set_urgent(false);
    for result in sender
        .send_message_to_group(
            recipients,
            ContentBody::DataMessage(message),
            timestamp,
            false,
        )
        .await
    {
        match result {
            // Someone who has left Signal.
            Ok(_) | Err(MessageSenderError::NotFound { .. }) => {}
            Err(error) => return Err(error.into()),
        }
    }
    Ok(())
}

/// Everyone a group's news is for: members and invited.
fn everyone(group: &libsignal_service::groups_v2::Group) -> Vec<ServiceId> {
    group
        .members
        .iter()
        .map(|member| ServiceId::from(member.aci))
        .chain(group.members_pending_profile_key.iter().map(|p| p.address))
        .collect()
}

/// Reads the group again and keeps its state, with a line for each change.
async fn keep_state(
    client: &mut Client,
    chat: &ChatId,
    key: &MasterKey,
) -> Result<libsignal_service::groups_v2::Group> {
    let group = groups::fetch(client, key).await?;
    group_state::update(&client.db, chat, &GroupState::from_group(&group), now())?;
    Ok(group)
}

/// Makes a group (S13, S14). People whose profile key Flim has not seen cannot
/// be added directly; they are invited.
pub async fn create(client: &mut Client, new: NewGroup) -> Result<CreatedGroup> {
    check_text(&new.title, MOST_TITLE, false)?;
    check_text(&new.description, MOST_DESCRIPTION, true)?;
    let mut key = [0_u8; 32];
    rand::rng().fill_bytes(&mut key);
    let ops = GroupOperations::new(secret_params(&key));
    let params = client.configuration().zkgroup_server_public_params;
    let own = client.own_service_id();

    let own_credential = credential(
        client,
        client.account.aci(),
        client.account.profile_key,
        &params,
    )
    .await?;
    let mut candidates = Vec::new();
    let mut invited = Vec::new();
    for member in &new.members {
        let Some(id) = ServiceId::parse_from_service_id_string(member).filter(|id| *id != own)
        else {
            continue;
        };
        let credential = match (id, crate::profile::key_of(&client.db, member)?) {
            (ServiceId::Aci(aci), Some(profile_key)) => {
                credential(client, aci, profile_key, &params).await.ok()
            }
            _ => None,
        };
        if credential.is_none() {
            invited.push(member.clone());
        }
        candidates.push(GroupMemberCandidate {
            service_id: id,
            credential,
        });
    }
    let mut manager = groups::manager(client).await?;
    let avatar = match &new.picture {
        Some(bytes) => manager.upload_avatar(&mut rand::rng(), &key, bytes).await?,
        None => String::new(),
    };
    let access = AccessControl {
        attributes: AccessRequired::Member,
        members: AccessRequired::Member,
        add_from_invite_link: AccessRequired::Unsatisfiable,
        member_label: AccessRequired::Member,
    };
    let timer = (new.timer > 0).then_some(Timer {
        duration: new.timer,
    });
    let group = ops
        .encrypt_group_with_credentials(
            &new.title,
            (!new.description.is_empty()).then_some(new.description.as_str()),
            timer.as_ref(),
            Some(&access),
            &own_credential,
            &candidates,
            &params,
            avatar,
            &mut rand::rng(),
        )
        .map_err(|_| Error::Invalid("group"))?;
    manager.create_group(&mut rand::rng(), &key, group).await?;

    let chat = ChatId::Group(key);
    client.db.run(|c| {
        c.execute(
            "INSERT OR IGNORE INTO chats (id, first_activity, accepted) VALUES (?1, ?2, 1)",
            rusqlite::params![chat.to_text(), now() as i64],
        )
    })?;
    let fetched = keep_state(client, &chat, &key).await?;
    announce(client, &key, fetched.version, None, everyone(&fetched)).await?;
    Ok(CreatedGroup {
        chat_id: chat.to_text(),
        invited,
    })
}

/// One change to a group, with what building it needs from the network.
pub(crate) enum Edit {
    Title(String),
    Description(String),
    /// The key of an uploaded picture; empty takes it away.
    Picture(String),
    Timer(u32),
    AddMember {
        credential: Box<ExpiringProfileKeyCredential>,
    },
    Invite(Aci),
    Remove(String),
    Role {
        id: String,
        admin: bool,
    },
    WhoCanEditDetails(Who),
    WhoCanAddMembers(Who),
    AnnouncementsOnly(bool),
    /// Turns the link on for these, or off for nobody.
    LinkAccess(Who),
    NewLinkPassword,
    Approve(String),
    Deny(String),
}

/// Builds the actions of an edit on top of the group as it is now.
pub(crate) fn actions_for(
    ops: &GroupOperations,
    group: &libsignal_service::groups_v2::Group,
    own: Aci,
    params: &ServerPublicParams,
    edit: &Edit,
) -> Result<Actions> {
    let mut actions = Actions {
        version: group.version + 1,
        ..Actions::default()
    };
    let bad = |_| Error::Invalid("group change");
    let mut rng = rand::rng();
    match edit {
        Edit::Title(title) => {
            actions.modify_title = Some(ops.build_modify_title_action(title, &mut rng))
        }
        Edit::Description(text) => {
            actions.modify_description = Some(ops.build_modify_description_action(text, &mut rng));
        }
        Edit::Picture(key) => {
            actions.modify_avatar = Some(ops.build_modify_avatar_action(key.clone()))
        }
        Edit::Timer(seconds) => {
            actions.modify_disappearing_message_timer =
                Some(ops.build_modify_disappearing_messages_timer_action(*seconds, &mut rng));
        }
        Edit::AddMember { credential } => {
            actions.add_members = vec![ops.build_add_member_action_with_credential(
                credential,
                Role::Default,
                params,
            )];
        }
        Edit::Invite(aci) => {
            actions.add_members_pending_profile_key = vec![
                ops.build_add_pending_member_action(ServiceId::from(*aci), own, Role::Default)
                    .map_err(bad)?,
            ];
        }
        Edit::Remove(id) => {
            let target = ServiceId::parse_from_service_id_string(id)
                .ok_or(Error::Invalid("not an account"))?;
            if group
                .members
                .iter()
                .any(|m| ServiceId::from(m.aci) == target)
            {
                let ServiceId::Aci(aci) = target else {
                    return Err(Error::Invalid("not an account"));
                };
                actions.delete_members = vec![ops.build_remove_member_action(aci).map_err(bad)?];
            } else if group
                .members_pending_profile_key
                .iter()
                .any(|p| p.address == target)
            {
                actions.delete_members_pending_profile_key = vec![
                    ops.build_remove_pending_member_action(target)
                        .map_err(bad)?,
                ];
            } else if let ServiceId::Aci(aci) = target
                && group
                    .members_pending_admin_approval
                    .iter()
                    .any(|r| r.aci == aci)
            {
                actions.delete_members_pending_admin_approval = vec![
                    ops.build_remove_requesting_member_action(aci)
                        .map_err(bad)?,
                ];
            } else {
                return Err(Error::Invalid("not in the group"));
            }
        }
        Edit::Role { id, admin } => {
            let aci = aci_of(id)?;
            if !group.members.iter().any(|m| m.aci == aci) {
                return Err(Error::Invalid("not in the group"));
            }
            let role = if *admin {
                Role::Administrator
            } else {
                Role::Default
            };
            actions.modify_member_roles = vec![
                ops.build_modify_member_role_action(aci, role)
                    .map_err(bad)?,
            ];
        }
        Edit::WhoCanEditDetails(who) => {
            actions.modify_attributes_access = Some(libsignal_service::proto::group_change::actions::ModifyAttributesAccessControlAction {
                attributes_access: proto_access(*who),
            });
        }
        Edit::WhoCanAddMembers(who) => {
            actions.modify_member_access = Some(
                libsignal_service::proto::group_change::actions::ModifyMembersAccessControlAction {
                    members_access: proto_access(*who),
                },
            );
        }
        Edit::AnnouncementsOnly(on) => {
            actions.modify_announcements_only = Some(
                libsignal_service::proto::group_change::actions::ModifyAnnouncementsOnlyAction {
                    announcements_only: *on,
                },
            );
        }
        Edit::LinkAccess(who) => {
            actions.modify_add_from_invite_link_access =
                Some(ops.build_modify_invite_link_access_action(required(*who)));
            // The first time the link is on it needs a password.
            if *who != Who::Nobody && group.invite_link_password.is_empty() {
                actions.modify_invite_link_password =
                    Some(ops.build_modify_invite_link_password_action(
                        GroupInviteLink::new_password(&mut rng),
                    ));
            }
        }
        Edit::NewLinkPassword => {
            actions.modify_invite_link_password = Some(
                ops.build_modify_invite_link_password_action(GroupInviteLink::new_password(
                    &mut rng,
                )),
            );
        }
        Edit::Approve(id) => {
            let aci = aci_of(id)?;
            if !group
                .members_pending_admin_approval
                .iter()
                .any(|r| r.aci == aci)
            {
                return Err(Error::Invalid("no such request"));
            }
            actions.promote_members_pending_admin_approval = vec![
                ops.build_promote_requesting_member_action(aci, Role::Default)
                    .map_err(bad)?,
            ];
        }
        Edit::Deny(id) => {
            let aci = aci_of(id)?;
            actions.delete_members_pending_admin_approval = vec![
                ops.build_remove_requesting_member_action(aci)
                    .map_err(bad)?,
            ];
        }
    }
    Ok(actions)
}

fn proto_access(who: Who) -> i32 {
    use libsignal_service::proto::access_control::AccessRequired as A;
    (match who {
        Who::Anyone => A::Any,
        Who::Members => A::Member,
        Who::Admins => A::Administrator,
        Who::Nobody => A::Unsatisfiable,
    }) as i32
}

/// Makes one change. If someone else changed the group at the same moment,
/// it is made again on top of what they did, up to three times.
async fn change(client: &mut Client, chat: &ChatId, edit: Edit) -> Result<()> {
    let key = key_of(chat)?;
    let ops = GroupOperations::new(secret_params(&key));
    let params = client.configuration().zkgroup_server_public_params;
    let own = client.account.aci();
    let mut tries = 0;
    loop {
        tries += 1;
        let group = groups::fetch(client, &key).await?;
        let actions = actions_for(&ops, &group, own, &params, &edit)?;
        let mut manager = groups::manager(client).await?;
        match manager.modify_group(&mut rand::rng(), &key, actions).await {
            Ok(signed) => {
                let fresh = keep_state(client, chat, &key).await?;
                // Someone taken out or turned down is told too: they can no longer read the group.
                let mut to = everyone(&fresh);
                for person in everyone(&group) {
                    if !to.contains(&person) {
                        to.push(person);
                    }
                }
                return announce(
                    client,
                    &key,
                    fresh.version,
                    Some(signed.encode_to_vec()),
                    to,
                )
                .await;
            }
            Err(ServiceError::UnhandledResponseCode { status, .. })
                if status.as_u16() == 409 && tries < 3 => {}
            Err(error) => return Err(error.into()),
        }
    }
}

pub async fn set_title(client: &mut Client, chat: &ChatId, title: &str) -> Result<()> {
    check_text(title, MOST_TITLE, false)?;
    permitted(client, chat, |p| p.can_edit_details)?;
    change(client, chat, Edit::Title(title.to_owned())).await
}

pub async fn set_description(client: &mut Client, chat: &ChatId, text: &str) -> Result<()> {
    check_text(text, MOST_DESCRIPTION, true)?;
    permitted(client, chat, |p| p.can_edit_details)?;
    change(client, chat, Edit::Description(text.to_owned())).await
}

/// A new picture, or none to take it away.
pub async fn set_picture(client: &mut Client, chat: &ChatId, picture: Option<&[u8]>) -> Result<()> {
    permitted(client, chat, |p| p.can_edit_details)?;
    let key = match picture {
        Some(bytes) => {
            let master = key_of(chat)?;
            groups::manager(client)
                .await?
                .upload_avatar(&mut rand::rng(), &master, bytes)
                .await?
        }
        None => String::new(),
    };
    change(client, chat, Edit::Picture(key)).await
}

pub async fn set_timer(client: &mut Client, chat: &ChatId, seconds: u32) -> Result<()> {
    permitted(client, chat, |p| p.can_edit_details)?;
    change(client, chat, Edit::Timer(seconds)).await
}

/// Adds people, one change each. Those whose profile key is not known are
/// invited. If a change fails after others went through, what was done and
/// who is left are returned; if the first one fails, the error is.
pub async fn add_members(
    client: &mut Client,
    chat: &ChatId,
    ids: &[String],
) -> Result<AddedMembers> {
    permitted(client, chat, |p| p.can_add_members)?;
    let params = client.configuration().zkgroup_server_public_params;
    let state = group_state::load(&client.db, chat)?.ok_or(Error::UnknownChat)?;
    let todo: Vec<&String> = ids
        .iter()
        .filter(|id| !state.members.iter().any(|m| &m.id == *id) && !state.invited.contains(id))
        .collect();
    let mut result = AddedMembers::default();
    for (done, id) in todo.iter().enumerate() {
        match add_one(client, chat, id, &params).await {
            Ok(true) => result.invited.push((*id).clone()),
            Ok(false) => {}
            Err(error) if done == 0 => return Err(error),
            Err(_) => {
                result.left = todo[done..].iter().map(|id| (*id).clone()).collect();
                break;
            }
        }
    }
    Ok(result)
}

/// One person. True if they could only be invited.
async fn add_one(
    client: &mut Client,
    chat: &ChatId,
    id: &str,
    params: &libsignal_service::zkgroup::ServerPublicParams,
) -> Result<bool> {
    let aci = aci_of(id)?;
    let credential = match crate::profile::key_of(&client.db, id)? {
        Some(key) => credential(client, aci, key, params).await.ok(),
        None => None,
    };
    match credential {
        Some(credential) => {
            let credential = Box::new(credential);
            change(client, chat, Edit::AddMember { credential }).await?;
            Ok(false)
        }
        None => {
            change(client, chat, Edit::Invite(aci)).await?;
            Ok(true)
        }
    }
}

/// Takes someone out, withdraws an invitation, or turns a request down.
pub async fn remove(client: &mut Client, chat: &ChatId, id: &str) -> Result<()> {
    permitted(client, chat, |p| p.can_manage_members)?;
    if id == client.own_service_id().service_id_string() {
        return Err(Error::NotAllowed);
    }
    change(client, chat, Edit::Remove(id.to_owned())).await
}

pub async fn set_admin(client: &mut Client, chat: &ChatId, id: &str, admin: bool) -> Result<()> {
    permitted(client, chat, |p| p.can_manage_members)?;
    change(
        client,
        chat,
        Edit::Role {
            id: id.to_owned(),
            admin,
        },
    )
    .await
}

pub async fn set_who_can_edit_details(client: &mut Client, chat: &ChatId, who: Who) -> Result<()> {
    permitted(client, chat, |p| p.is_admin)?;
    if !matches!(who, Who::Members | Who::Admins) {
        return Err(Error::Invalid("who"));
    }
    change(client, chat, Edit::WhoCanEditDetails(who)).await
}

pub async fn set_who_can_add_members(client: &mut Client, chat: &ChatId, who: Who) -> Result<()> {
    permitted(client, chat, |p| p.is_admin)?;
    if !matches!(who, Who::Members | Who::Admins) {
        return Err(Error::Invalid("who"));
    }
    change(client, chat, Edit::WhoCanAddMembers(who)).await
}

pub async fn set_announcements_only(client: &mut Client, chat: &ChatId, on: bool) -> Result<()> {
    permitted(client, chat, |p| p.is_admin)?;
    change(client, chat, Edit::AnnouncementsOnly(on)).await
}

/// Who may use the link: nobody turns it off, anyone joins, admins approve.
pub async fn set_link(client: &mut Client, chat: &ChatId, who: Who) -> Result<()> {
    permitted(client, chat, |p| p.can_manage_link)?;
    if who == Who::Members {
        return Err(Error::Invalid("who"));
    }
    change(client, chat, Edit::LinkAccess(who)).await
}

/// Makes the links given out so far useless.
pub async fn reset_link(client: &mut Client, chat: &ChatId) -> Result<()> {
    permitted(client, chat, |p| p.can_manage_link)?;
    change(client, chat, Edit::NewLinkPassword).await
}

/// The link to share, if it is on.
pub async fn link(client: &mut Client, chat: &ChatId) -> Result<Option<String>> {
    let key = key_of(chat)?;
    let group = groups::fetch(client, &key).await?;
    let on = group.access_control.as_ref().is_some_and(|a| {
        matches!(
            a.add_from_invite_link,
            AccessRequired::Any | AccessRequired::Administrator
        )
    });
    Ok((on && !group.invite_link_password.is_empty()).then(|| {
        GroupInviteLink {
            master_key: key,
            password: group.invite_link_password,
        }
        .to_url()
    }))
}

pub async fn approve(client: &mut Client, chat: &ChatId, id: &str) -> Result<()> {
    permitted(client, chat, |p| p.can_manage_link)?;
    change(client, chat, Edit::Approve(id.to_owned())).await
}

pub async fn deny(client: &mut Client, chat: &ChatId, id: &str) -> Result<()> {
    permitted(client, chat, |p| p.can_manage_link)?;
    change(client, chat, Edit::Deny(id.to_owned())).await
}

/// Leaves a group. The last admin must pick another first. The chat stays
/// readable, with a line in place of the composer.
pub async fn leave(client: &mut Client, chat: &ChatId) -> Result<()> {
    permitted(client, chat, |p| {
        p.can_leave && !p.must_pick_admin_before_leaving
    })?;
    let key = key_of(chat)?;
    let ops = GroupOperations::new(secret_params(&key));
    let own = client.account.aci();
    let mut tries = 0;
    let (group, signed) = loop {
        tries += 1;
        let group = groups::fetch(client, &key).await?;
        let mut actions = Actions {
            version: group.version + 1,
            ..Actions::default()
        };
        actions.delete_members = vec![
            ops.build_remove_member_action(own)
                .map_err(|_| Error::Invalid("group change"))?,
        ];
        match groups::manager(client)
            .await?
            .modify_group(&mut rand::rng(), &key, actions)
            .await
        {
            Ok(signed) => break (group, signed),
            Err(ServiceError::UnhandledResponseCode { status, .. })
                if status.as_u16() == 409 && tries < 3 => {}
            Err(error) => return Err(error.into()),
        }
    };
    // Nobody can read the group for the user any more: the state is made here.
    let mut state = GroupState::from_group(&group);
    state.revision = group.version + 1;
    let own_text = client.own_service_id().service_id_string();
    state.members.retain(|m| m.id != own_text);
    group_state::update(&client.db, chat, &state, now())?;
    announce(
        client,
        &key,
        group.version + 1,
        Some(signed.encode_to_vec()),
        everyone(&group),
    )
    .await
}

/// What a group link shows before joining.
pub async fn join_info(client: &mut Client, url: &str) -> Result<JoinInfo> {
    let link = GroupInviteLink::parse(url).ok_or(Error::Invalid("group link"))?;
    let info = groups::manager(client)
        .await?
        .group_join_info(&mut rand::rng(), &link)
        .await?;
    Ok(JoinInfo {
        title: info.title,
        description: info.description_text.unwrap_or_default(),
        member_count: info.member_count,
        needs_approval: info.add_from_invite_link == AccessRequired::Administrator,
        waiting: info.pending_admin_approval,
    })
}

/// Joins through a link, or asks to where an admin must approve.
pub async fn join(client: &mut Client, url: &str) -> Result<Joined> {
    let link = GroupInviteLink::parse(url).ok_or(Error::Invalid("group link"))?;
    let params = client.configuration().zkgroup_server_public_params;
    let mut manager = groups::manager(client).await?;
    let info = manager.group_join_info(&mut rand::rng(), &link).await?;
    if info.pending_admin_approval {
        return Ok(Joined::Asked);
    }
    let ops = GroupOperations::new(secret_params(&link.master_key));
    let own_credential = credential(
        client,
        client.account.aci(),
        client.account.profile_key,
        &params,
    )
    .await?;
    let mut actions = Actions {
        version: info.version + 1,
        ..Actions::default()
    };
    let asks = match info.add_from_invite_link {
        AccessRequired::Any => {
            actions.add_members =
                vec![ops.build_join_from_invite_link_action(&own_credential, &params)];
            false
        }
        AccessRequired::Administrator => {
            actions.add_members_pending_admin_approval =
                vec![ops.build_request_to_join_action(&own_credential, &params)];
            true
        }
        _ => return Err(Error::NotAllowed),
    };
    let signed = groups::manager(client)
        .await?
        .modify_group_from_invite_link(&mut rand::rng(), &link, actions)
        .await?;
    if asks {
        return Ok(Joined::Asked);
    }
    let chat = ChatId::Group(link.master_key);
    client.db.run(|c| {
        c.execute(
            "INSERT OR IGNORE INTO chats (id, first_activity, accepted) VALUES (?1, ?2, 1)",
            rusqlite::params![chat.to_text(), now() as i64],
        )
    })?;
    let fresh = keep_state(client, &chat, &link.master_key).await?;
    announce(
        client,
        &link.master_key,
        fresh.version,
        Some(signed.encode_to_vec()),
        everyone(&fresh),
    )
    .await?;
    Ok(Joined::Member {
        chat_id: chat.to_text(),
    })
}

/// The group's picture, if it has one. The last one read is kept, by the name
/// Signal gives the picture, so that it is fetched once.
pub async fn picture(client: &mut Client, chat: &ChatId) -> Result<Option<Vec<u8>>> {
    let key = key_of(chat)?;
    let group = groups::fetch(client, &key).await?;
    if group.avatar.is_empty() {
        return Ok(None);
    }
    let kept = format!("group_picture:{}", chat.to_text());
    if let Some(bytes) = client.db.get(&kept)?
        && let Some((name, picture)) = bytes.split_at_checked(group.avatar.len())
        && name == group.avatar.as_bytes()
    {
        return Ok(Some(picture.to_vec()));
    }
    let picture = groups::manager(client)
        .await?
        .retrieve_avatar(&group.avatar, secret_params(&key))
        .await?;
    if let Some(picture) = &picture {
        let mut bytes = group.avatar.clone().into_bytes();
        bytes.extend_from_slice(picture);
        client.db.set(&kept, &bytes)?;
    }
    Ok(picture)
}
