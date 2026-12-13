---
id: 019
slug: settings
title: Settings
kind: product
status:
  core: accepted
  ios: accepted
  android: deferred
created: 2026-12-13
amends: []
---

# 019 — Settings

## Intent

Settings hold what is about Flim itself, and the list of blocked people. Everything else is managed in Signal.

## Acceptance

- [ ] All settings fit on one page, with transcription first.
- [ ] The user can choose light, dark or the phone's own appearance.
- [ ] The user can turn reaction notifications, read receipts, typing indicators and link previews on and off for Flim, without changing their other devices.
- [ ] The user can see and unblock the people and groups they have blocked.
- [ ] It is clear which things are changed in Signal instead.
- [ ] The user can save a log file to send when something goes wrong, and see beforehand what it does not contain.

## Non-goals

- Editing the profile, other privacy settings or other linked devices.
- Notification sounds and previews. They follow the phone's settings.

Design: [`019-settings.design.md`](019-settings.design.md)

## Verification

### core

- Tests: none yet

### ios

- Tests: none yet

### android

- deferred

## History

- 2026-12-13: proposed
- 2026-12-13: added link previews to the settings
- 2026-12-13: added the list of blocked people
- 2026-12-13: the intent mentions the list of blocked people
- 2026-12-13: accepted
