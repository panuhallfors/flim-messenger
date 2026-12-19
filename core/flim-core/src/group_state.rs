// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

//! What a group is and what each member may do in it (decision 014): the
//! state is kept on the phone, changes between two states become quiet lines
//! in the chat, and the rules say which actions to offer.

use libsignal_service::groups_v2::{AccessRequired, Group, Role};
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};

use crate::{
    Result,
    conversation::{self, ChatEvent},
    db::Db,
    messages::ChatId,
};

/// Who may do something in a group.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum Who {
    /// Anyone, also someone outside the group.
    Anyone,
    Members,
    Admins,
    /// Nobody: the link cannot be used.
    Nobody,
}

impl From<AccessRequired> for Who {
    fn from(access: AccessRequired) -> Self {
        match access {
            AccessRequired::Any => Self::Anyone,
            AccessRequired::Member => Self::Members,
            AccessRequired::Unsatisfiable => Self::Nobody,
            // Unknown is taken as the strictest that still lets admins act.
            AccessRequired::Administrator | AccessRequired::Unknown => Self::Admins,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct Member {
    /// Account identifier.
    pub id: String,
    pub admin: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct GroupState {
    pub revision: u32,
    pub title: String,
    pub description: String,
    /// Disappearing messages, in seconds, 0 for off.
    pub timer: u32,
    pub members: Vec<Member>,
    /// Invited and not yet joined, by identifier.
    pub invited: Vec<String>,
    /// Asked to join through the link and waiting for an admin.
    pub requesting: Vec<String>,
    pub who_can_edit_details: Who,
    pub who_can_add_members: Who,
    /// Who may join through the link, or ask to.
    pub link_access: Who,
    /// Only admins may write.
    pub announcements_only: bool,
}

impl GroupState {
    pub fn from_group(group: &Group) -> Self {
        let access = group.access_control.as_ref();
        let who = |pick: fn(&libsignal_service::groups_v2::AccessControl) -> AccessRequired,
                   default: Who| access.map_or(default, |a| pick(a).into());
        Self {
            revision: group.version,
            title: group.title.clone(),
            description: group.description_text.clone().unwrap_or_default(),
            timer: group
                .disappearing_messages_timer
                .as_ref()
                .map_or(0, |t| t.duration),
            members: group
                .members
                .iter()
                .map(|member| Member {
                    id: member.aci.service_id_string(),
                    admin: member.role == Role::Administrator,
                })
                .collect(),
            invited: group
                .members_pending_profile_key
                .iter()
                .map(|pending| pending.address.service_id_string())
                .collect(),
            requesting: group
                .members_pending_admin_approval
                .iter()
                .map(|member| member.aci.service_id_string())
                .collect(),
            who_can_edit_details: who(|a| a.attributes, Who::Members),
            who_can_add_members: who(|a| a.members, Who::Members),
            link_access: who(|a| a.add_from_invite_link, Who::Nobody),
            announcements_only: group.announcements_only,
        }
    }
}

/// What the user may do in a group; the apps offer nothing else.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct Permissions {
    pub is_member: bool,
    pub is_admin: bool,
    /// The composer is shown; otherwise the reason is a line in its place.
    pub can_send: bool,
    pub can_edit_details: bool,
    pub can_add_members: bool,
    pub can_manage_members: bool,
    pub can_manage_link: bool,
    pub can_leave: bool,
    /// The last admin must choose a new one first.
    pub must_pick_admin_before_leaving: bool,
}

fn allowed(who: Who, is_member: bool, is_admin: bool) -> bool {
    match who {
        Who::Anyone | Who::Members => is_member,
        Who::Admins => is_admin,
        Who::Nobody => false,
    }
}

pub fn permissions(group: &GroupState, own: &str) -> Permissions {
    let me = group.members.iter().find(|member| member.id == own);
    let is_member = me.is_some();
    let is_admin = me.is_some_and(|member| member.admin);
    let admins = group.members.iter().filter(|member| member.admin).count();
    Permissions {
        is_member,
        is_admin,
        can_send: is_member && (!group.announcements_only || is_admin),
        can_edit_details: allowed(group.who_can_edit_details, is_member, is_admin),
        can_add_members: allowed(group.who_can_add_members, is_member, is_admin),
        can_manage_members: is_admin,
        can_manage_link: is_admin,
        can_leave: is_member,
        must_pick_admin_before_leaving: is_admin && admins == 1 && group.members.len() > 1,
    }
}

/// One change between two states of a group.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum GroupChange {
    Added { id: String },
    Left { id: String },
    Invited { id: String },
    Joined { id: String },
    RequestedToJoin { id: String },
    MadeAdmin { id: String },
    NoLongerAdmin { id: String },
    Renamed { title: String },
    DescriptionChanged,
    TimerChanged { seconds: u32 },
    AnnouncementsOnly { on: bool },
}

/// What changed, in a fixed order.
pub fn changes(old: &GroupState, new: &GroupState) -> Vec<GroupChange> {
    let mut changes = Vec::new();
    let is_in = |state: &GroupState, id: &str| state.members.iter().any(|m| m.id == id);
    let is_admin =
        |state: &GroupState, id: &str| state.members.iter().any(|m| m.id == id && m.admin);
    for member in &new.members {
        if !is_in(old, &member.id) {
            changes.push(
                if old.invited.contains(&member.id) || old.requesting.contains(&member.id) {
                    GroupChange::Joined {
                        id: member.id.clone(),
                    }
                } else {
                    GroupChange::Added {
                        id: member.id.clone(),
                    }
                },
            );
        } else if member.admin && !is_admin(old, &member.id) {
            changes.push(GroupChange::MadeAdmin {
                id: member.id.clone(),
            });
        } else if !member.admin && is_admin(old, &member.id) {
            changes.push(GroupChange::NoLongerAdmin {
                id: member.id.clone(),
            });
        }
    }
    for member in &old.members {
        if !is_in(new, &member.id) {
            changes.push(GroupChange::Left {
                id: member.id.clone(),
            });
        }
    }
    for id in new.invited.iter().filter(|id| !old.invited.contains(id)) {
        changes.push(GroupChange::Invited { id: id.clone() });
    }
    for id in new
        .requesting
        .iter()
        .filter(|id| !old.requesting.contains(id))
    {
        changes.push(GroupChange::RequestedToJoin { id: id.clone() });
    }
    if old.title != new.title {
        changes.push(GroupChange::Renamed {
            title: new.title.clone(),
        });
    }
    if old.description != new.description {
        changes.push(GroupChange::DescriptionChanged);
    }
    if old.timer != new.timer {
        changes.push(GroupChange::TimerChanged { seconds: new.timer });
    }
    if old.announcements_only != new.announcements_only {
        changes.push(GroupChange::AnnouncementsOnly {
            on: new.announcements_only,
        });
    }
    changes
}

pub fn load(db: &Db, chat: &ChatId) -> Result<Option<GroupState>> {
    let text: Option<Option<String>> = db.run(|c| {
        c.query_row(
            "SELECT state FROM group_state WHERE chat_id = ?1",
            [chat.to_text()],
            |row| row.get(0),
        )
        .optional()
    })?;
    Ok(text
        .flatten()
        .and_then(|text| serde_json::from_str(&text).ok()))
}

/// A message named this revision of the group: if the state on the phone is
/// older, it must be fetched.
pub(crate) fn note_revision(db: &Db, chat: &ChatId, revision: u32) -> Result<()> {
    db.run(|c| {
        c.execute(
            "INSERT INTO group_state (chat_id, known_revision) VALUES (?1, ?2)
             ON CONFLICT (chat_id) DO UPDATE SET known_revision = MAX(known_revision, ?2)",
            params![chat.to_text(), revision],
        )
    })?;
    Ok(())
}

/// The groups whose state on the phone is older than a revision some message
/// named, or that have never been fetched.
pub fn stale(db: &Db) -> Result<Vec<ChatId>> {
    let ids: Vec<String> = db.run(|c| {
        c.prepare(
            "SELECT chat_id FROM group_state WHERE state IS NULL
             OR json_extract(state, '$.revision') < known_revision",
        )?
        .query_map([], |row| row.get(0))?
        .collect()
    })?;
    ids.iter().map(|id| ChatId::parse(id)).collect()
}

/// Takes a fetched state: keeps it, and adds a quiet line to the chat for each
/// change since the last one. The first state, and one that is not newer than
/// the one kept, add no lines. `at` is when the lines are dated.
pub fn update(db: &Db, chat: &ChatId, new: &GroupState, at: u64) -> Result<Vec<GroupChange>> {
    let old = load(db, chat)?;
    if old.as_ref().is_some_and(|old| old.revision >= new.revision) {
        return Ok(Vec::new());
    }
    let found = old.as_ref().map_or_else(Vec::new, |old| changes(old, new));
    let text = serde_json::to_string(new).map_err(|_| crate::Error::Invalid("group state"))?;
    db.run(|c| {
        c.execute(
            "INSERT INTO group_state (chat_id, known_revision, state) VALUES (?1, ?2, ?3)
             ON CONFLICT (chat_id) DO UPDATE SET state = ?3, known_revision = MAX(known_revision, ?2)",
            params![chat.to_text(), new.revision, text],
        )
    })?;
    for (index, change) in found.iter().enumerate() {
        conversation::group_line(db, chat, change, at + index as u64)?;
    }
    Ok(found)
}

impl ChatEvent {
    pub(crate) fn group(change: &GroupChange) -> Self {
        Self::GroupChanged {
            change: change.clone(),
        }
    }
}

/// A change as the text a chat line keeps.
pub(crate) fn encode(change: &GroupChange) -> String {
    match change {
        GroupChange::Added { id } => format!("added:{id}"),
        GroupChange::Left { id } => format!("left:{id}"),
        GroupChange::Invited { id } => format!("invited:{id}"),
        GroupChange::Joined { id } => format!("joined:{id}"),
        GroupChange::RequestedToJoin { id } => format!("requested:{id}"),
        GroupChange::MadeAdmin { id } => format!("admin:{id}"),
        GroupChange::NoLongerAdmin { id } => format!("member:{id}"),
        GroupChange::Renamed { title } => format!("title:{title}"),
        GroupChange::DescriptionChanged => "description:".to_owned(),
        GroupChange::TimerChanged { seconds } => format!("timer:{seconds}"),
        GroupChange::AnnouncementsOnly { on } => format!("announcements:{on}"),
    }
}

pub(crate) fn decode(text: &str) -> Option<GroupChange> {
    let (kind, rest) = text.split_once(':')?;
    let id = || rest.to_owned();
    Some(match kind {
        "added" => GroupChange::Added { id: id() },
        "left" => GroupChange::Left { id: id() },
        "invited" => GroupChange::Invited { id: id() },
        "joined" => GroupChange::Joined { id: id() },
        "requested" => GroupChange::RequestedToJoin { id: id() },
        "admin" => GroupChange::MadeAdmin { id: id() },
        "member" => GroupChange::NoLongerAdmin { id: id() },
        "title" => GroupChange::Renamed { title: id() },
        "description" => GroupChange::DescriptionChanged,
        "timer" => GroupChange::TimerChanged {
            seconds: rest.parse().ok()?,
        },
        "announcements" => GroupChange::AnnouncementsOnly {
            on: rest.parse().ok()?,
        },
        _ => return None,
    })
}
