---
id: 013
slug: unsupported-messages
title: Messages Flim cannot show
kind: product
status:
  core: accepted
  ios: accepted
  android: deferred
created: 2026-12-13
amends: []
---

# 013 — Messages Flim cannot show

## Intent

When a message uses something Flim does not support, the user can see that something arrived and where to open it.

## Acceptance

- [ ] A message that Flim cannot show appears in the right place in the chat, says who sent it, and says it can be opened in Signal.
- [ ] Features Flim leaves out on purpose do not fill chats with placeholders.
- [ ] After an update that adds support, messages received earlier show properly where possible.

## Non-goals

- Supporting every Signal feature.

Design: [`013-unsupported-messages.design.md`](013-unsupported-messages.design.md)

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
