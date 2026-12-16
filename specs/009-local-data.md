---
id: 009
slug: local-data
title: Data on the phone
kind: product
status:
  core: implementing
  ios: accepted
  android: deferred
created: 2026-12-13
amends: []
---

# 009 — Data on the phone

## Intent

Messages on the phone are encrypted, vanish when they should, and are removed when the user unlinks Flim.

## Acceptance

- [ ] Messages and media stored by Flim cannot be read by copying its files off the phone.
- [ ] Flim's messages are not included in phone or cloud backups.
- [ ] A disappearing message vanishes from Flim on time, including its media, transcript and summary, also if the app was closed at that moment.
- [ ] When the user unlinks Flim in Flim, everything is removed from the phone, and the device disappears from Signal's list.
- [ ] When Flim has been unlinked from elsewhere, the user is told, can still read what is on the phone, and can link again or delete it all.

## Non-goals

- A separate passcode or face lock for Flim.
- Backing up or exporting chats.
- Protection against someone who controls an unlocked phone.

Design: [`009-local-data.design.md`](009-local-data.design.md)

## Verification

### core

- Tests (2026-12-14, pass): `d009_the_database_is_encrypted_and_opens_only_with_its_key`, `d009_erasing_leaves_no_account_or_messages`.
- Not yet: disappearing messages, media, unlinked from elsewhere.

### ios

- Tests: none yet

### android

- deferred

## History

- 2026-12-13: proposed
- 2026-12-13: accepted
- 2026-12-14: core implementing: the first slice, to check the assumptions above
