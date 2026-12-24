---
id: 036
slug: decryption-retry
title: Asking for an unreadable message to be sent again
kind: product
status:
  core: draft
  ios: draft
  android: deferred
created: 2026-12-24
amends: [013]
---

# 036 — Asking for an unreadable message to be sent again

## Intent

When a message from someone cannot be decrypted, Flim asks the sender to send it again, as Signal's own apps do. Most of the time the message then arrives in its place. When it does not, the chat says that a message couldn't be read, so the user knows something is missing.

## Acceptance

- [ ] A message that cannot be decrypted is asked for again from its sender, once, without the user doing anything and without a line in the chat.
- [ ] When the sender sends it again, it appears in the chat in its right place and nothing about the failure is left behind.
- [ ] When no new copy comes, the chat shows "A message couldn't be read" in the place of the message, from the sender that it was meant to be from.
- [ ] A message that arrives twice never makes a request or a line: only a message that was not stored makes them.
- [ ] A broken session with one person cannot cause more than a few requests to them.

## Non-goals

- Repairing a broken session by other means, such as archiving it or asking for new keys.
- Telling the user why it failed.
- Messages that fail in a way the sender cannot fix, such as a removed device.

## Notes

- Decision 013 asks for the line only after Signal's normal attempt has failed. It could not be built because the core cannot send the request. This decision supplies the request and the line.
- libsignal-service-rs has a sender only for a group's sender-key failure. The one-to-one case needs a sibling function in the vendored copy, which decision 003 says is discussed first.
- Outline that this follows: `specs/future/decryption-retry.md`.

Design: [`036-decryption-retry.design.md`](036-decryption-retry.design.md)

## Verification

### Prove early

- That a Signal device answers a request made like this by sending the message again on a new session. The fake server can only show that the request goes out. It needs a second account on live Signal (`MANUAL-TESTS.md`).
- That a failure can be provoked on purpose, for example by resetting a session, so that the whole path can be seen once.

### core

- Tests: none yet

### ios

- Tests: none yet
- Agent UI: none

### android

- deferred

## History

- 2026-12-24: draft, from `specs/future/decryption-retry.md`
