---
id: 014
slug: groups
title: Groups
kind: product
status:
  core: implementing
  ios: implementing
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
- Waiting: creating, changing, joining and leaving groups, the group link and requests to join. The library has the building blocks (`modify_group`, the action builders), but this decision says to cover them with live tests (decision 003), which need a second test account, so none of it is written yet. The lines do not name who made a change: that is in the signed change that comes with the message and is not read yet. Invitations from someone unknown as message requests (015) work as for a person, but the invitation itself is not read yet.

### ios

- Tests (2026-12-20, pass): `GroupInfoTests` (the members, the roles, the group's timer).
- Built: reading a group, its members and its timer.
- Not built: creating, renaming, adding, removing, leaving and joining, and join requests: the core can only read groups. Not run: the views are only syntax-checked here, and the snapshots and the real phone checks wait for step 4 on the Mac.

### android

- deferred

## History

- 2026-12-13: proposed
- 2026-12-13: accepted
- 2026-12-20: core implementing: group state, change lines and the rules; changing groups waits for live tests
- 2026-12-20: iOS written (part is built), not yet compiled on the Mac
