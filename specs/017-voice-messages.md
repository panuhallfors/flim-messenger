---
id: 017
slug: voice-messages
title: Recording and playing voice messages
kind: product
status:
  core: accepted
  ios: accepted
  android: deferred
created: 2026-12-13
amends: []
---

# 017 — Recording and playing voice messages

## Intent

Sending a voice message is the quickest thing to do in Flim, and listening to one is simple.

## Acceptance

- [ ] The record button is the main button in every chat. One tap starts a hands-free recording, and the next tap sends it.
- [ ] Holding the button records for as long as it is held, and letting go sends.
- [ ] A recording can always be cancelled before it is sent.
- [ ] A recording is never lost or sent by accident because of a phone call or because the app was closed.
- [ ] The user can listen faster than normal speed.
- [ ] Voice messages play in the official apps as voice messages, and theirs play in Flim.

## Non-goals

- Title, summary and transcript (decisions 023–027).
- Listening to a recording before sending it.
- Editing recordings.

Design: [`017-voice-messages.design.md`](017-voice-messages.design.md)

## Verification

### core

- Tests: none yet

### ios

- Tests: none yet

### android

- deferred

## History

- 2026-12-13: proposed
- 2026-12-13: added playback speed
- 2026-12-13: accepted
