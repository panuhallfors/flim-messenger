---
id: 014
slug: groups
title: Groups
kind: product
status:
  core: built
  ios: built
  android: deferred
created: 2026-12-13
amends: []
---

# 014 — Groups

## Intent

The user can take full part in Signal groups from Flim, including making and managing them.

## Acceptance

- [ ] The user can create a group with a name, picture, description and message timer, and everyone invited sees it in their own app.
- [ ] Members see who is in the group, who manages it and what has changed.
- [ ] Admins can add and remove people, change roles, edit details, and manage the group link and requests to join.
- [ ] The user can join through a group link and leave a group.
- [ ] Flim never offers an action that the group's rules do not allow.

## Non-goals

- Old-style groups that Signal no longer supports.
- Group calls (decision 018).
- Communities or groups inside groups.

Design: [`014-groups.design.md`](014-groups.design.md)

## Verification

### core

- Tests (`core/flim-core`, 2026-12-20, pass): `d014_each_change_between_two_states_is_named`, `d014_a_new_state_adds_a_quiet_line_for_each_change_and_only_once`, `d014_a_message_naming_a_newer_revision_makes_the_group_stale`, `d014_a_member_is_offered_only_what_the_rules_allow`, `d014_where_only_admins_may_write_others_cannot_send`, `d014_the_last_admin_must_choose_a_new_one_before_leaving`, `d014_a_link_nobody_may_use_is_not_offered_and_unknown_rules_ask_for_an_admin`, `d014_a_group_line_keeps_its_change`, `d014_nothing_is_written_to_a_group_the_user_may_not_write_to`.
- Built: the state of a group on the phone, read again when a message names a newer revision (not in the notification extension), a quiet line for each change, and what the user may do in a group (`group_permissions`), which also stops writing where the rules do not allow it.
- Built later the same day: making a group, changing its name, description, picture and timer, adding (people whose profile key has been seen are added, the others are invited), removing, roles, who may edit and add, writing for admins only, the group link and its approval, answering requests, leaving, and joining by a link or asking to (`group_edit`). Every change is checked against the group's rules before anything is sent, is built on the next revision, is tried again on a revision conflict, and is told to the other members in a message with the signed change. Profile keys of people who write to the user are kept for this (`profile_keys`). Tests: `d014_each_change_is_built_on_top_of_the_next_revision`, `d014_removing_someone_depends_on_where_they_are`, `d014_a_role_is_changed_only_for_a_member_and_a_request_is_answered_only_if_there_is_one`, `d014_the_link_gets_a_password_the_first_time_it_is_turned_on_and_a_new_one_when_reset`, `d014_nothing_is_sent_that_the_groups_rules_do_not_allow`, `d014_the_last_admin_cannot_leave_and_an_outsider_cannot_do_anything`, `d014_text_that_signal_would_refuse_is_refused_here_first`.
- Waiting for live tests (decision 003, a second test account): what Signal's servers answer to each change, the real creation and joining with the official apps, and the picture upload. The lines do not name who made a change: that is in the signed change that comes with the message and is not read yet. Invitations from someone unknown as message requests (015) work as for a person, but the invitation itself is not read yet. A group's picture is fetched on request and kept (`group_picture`).

### ios

- Tests (2026-12-20, pass): `GroupInfoTests` (the members, the roles, the group's timer) and `GroupEditTests`, `GroupCreateTests`, `GroupJoinTests` (the rules shown as "not allowed", people who could only be invited, the link, leaving, a group needing a name and someone, the order of people, joining and asking).
- Built: reading a group; making one (people first, then name, picture, description and timer); editing details, adding and removing people, roles, who may do what, the link with its approval, requests, leaving (the last admin is told to pick another first) and joining from a link in a message. Not run: the views are only syntax-checked here, and the snapshots and the real phone checks wait for step 4 on the Mac.

### android

- deferred

## History

- 2026-12-13: proposed
- 2026-12-13: accepted
- 2026-12-20: core implementing: group state, change lines and the rules; changing groups waits for live tests
- 2026-12-20: iOS written (part is built), not yet compiled on the Mac
- 2026-12-20: core and iOS built: making and managing groups, the link, requests, leaving and joining; live checks wait for a second account
- 2026-12-24: adding several people reports who was added and who is left when a change fails partway
