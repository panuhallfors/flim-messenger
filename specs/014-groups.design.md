---
decision: 014
slug: groups
created: 2026-12-13
---

# 014 — Groups (design)

Companion to [`014-groups.md`](014-groups.md). **Replay-canonical** with that decision.

## Context

Boards: S13, S14, S20, S41. Group state is encrypted and kept on Signal's servers. Every client applies the same changes.

## Product design

### Creating (S13, S14)

1. Choose people: search, marks, and chosen people as chips that can be removed. "Next".
2. Name (required), picture, description, disappearing messages. Confirm.

People who cannot be added directly are invited, and Flim says so.

### Group info (S41)

- Picture, name, description, number of members.
- Quick action: Search.
- Disappearing messages, group link, media.
- Members with roles, and "Add members". Tapping a member opens their contact info. Admins also get "Make admin", "Remove admin" and "Remove from group" there.
- **Edit** holds name, picture, description, and who may add people, edit details and send messages.
- "Leave group". The last admin must choose a new one first.

### Links and requests

- The group link can be turned on and off, shared, reset, and set to need approval.
- Opening a group link shows the group's name, picture and size, then "Join" or "Ask to join".
- Admins see waiting requests in group info, with a quiet note in the chat.

### Being invited

An invitation from someone unknown is a message request (decision 015).

### Changes

- Each change is an event line in the chat: "Juho added Sara".
- If two people change the group at the same moment, the change is applied again on top of the newest state. If that is no longer possible, the user is told.
- After leaving or being removed, the chat stays readable, and the composer is replaced by a line that says why.

### Announcement groups

Where only admins may write, others see "Only admins can send messages" instead of the composer.

## Platform notes

- Core: group changes go through libsignal-service-rs. Creating and changing groups is recent there, so cover it with live tests (decision 003).

## Open issues

_(none)_

## History

- 2026-12-13: first write
- 2026-12-13: no Mute in group info (decision 032)
