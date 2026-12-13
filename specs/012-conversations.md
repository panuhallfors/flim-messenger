---
id: 012
slug: conversations
title: Conversations
kind: product
status:
  core: accepted
  ios: accepted
  android: deferred
created: 2026-12-13
amends: []
---

# 012 — Conversations

## Intent

Everyday text conversation works in Flim the way Signal users expect, in direct chats and groups.

## Acceptance

- [ ] Text, replies, reactions, edits and deletions sent from Flim look right in the official apps, and the other way round.
- [ ] The user can see whether a message is on its way, sent, delivered or read, and can retry one that failed.
- [ ] Everything the user sends or reads in Flim is reflected on their other devices.
- [ ] Links can be tapped and show a preview.
- [ ] The user can set how long messages last in a chat.
- [ ] A message written without a connection is sent when the connection returns.

## Non-goals

- Attachments and media (decision 016), voice messages (decision 017), group management (decision 014).
- Text formatting tools. Formatting made by others is shown.
- Scheduled messages, pinned messages and chat colours.

Design: [`012-conversations.design.md`](012-conversations.design.md)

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
