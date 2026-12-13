---
id: 014
slug: groups
title: Groups
kind: product
status:
  core: accepted
  ios: accepted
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

- Tests: none yet

### ios

- Tests: none yet

### android

- deferred

## History

- 2026-12-13: proposed
- 2026-12-13: accepted
