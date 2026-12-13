---
id: 032
slug: account-changes-from-flim
title: Pinning, muting and archiving from Flim
kind: product
status:
  core: deferred
  ios: deferred
  android: deferred
created: 2026-12-13
amends: [010, 014, 015, 022]
---

# 032 — Pinning, muting and archiving from Flim

## Intent

The user can pin, mute, archive and mark chats as unread in Flim, and the change shows on all their devices. Until then this is done in Signal, and Flim follows.

## Acceptance

- [ ] The user can pin, mute, archive and mark a chat as unread in Flim, and undo each.
- [ ] The change appears in the user's Signal apps, and changes made there appear in Flim.
- [ ] Muting in Flim also stops the doorbell for that chat at once.
- [ ] Changes made on two devices at the same time never lose or damage other account data.

## Non-goals

- Changing other account data, such as the profile or account settings.
- Nicknames and notes about contacts.

## Notes

- Signal keeps this data in its encrypted storage service. On 2026-12-13, libsignal-service-rs could read it and encrypt new records, but not send them. That part has to be written, preferably as a contribution to the library.
- A faulty write could damage account data on all the user's devices. That is why this waits.
- Accepting, blocking and unblocking do not need this (decision 015).

Design: none yet. It is written before implementation starts.

## Verification

### Prove early

- Writing with a dedicated test account, also at the same time from Flim and an official app, keeps every record intact, including kinds that Flim does not know.

### core

- deferred

### ios

- deferred

### android

- deferred

## History

- 2026-12-13: proposed, deferred
