---
id: 008
slug: linking
title: Linking to a Signal account
kind: product
status:
  core: accepted
  ios: accepted
  android: deferred
  server: accepted
  site: accepted
created: 2026-12-13
amends: []
---

# 008 — Linking to a Signal account

## Intent

The user links Flim to their Signal account with a QR code, also when Signal is on the same phone as Flim, and then sees their contacts and groups.

## Acceptance

- [ ] A user with Signal on another phone can link by scanning a code shown in Flim.
- [ ] A user with Signal on the same phone can link using a computer or any other screen with a browser, at their own pace.
- [ ] Switching between Flim and Signal during linking does not break it. If it does fail, the user can start again with one tap.
- [ ] The user names the device, and that name appears in Signal's list of linked devices.
- [ ] After linking, contacts, groups and pinned and muted chats appear. New messages arrive from then on.
- [ ] Nothing on `flim.me` or on Flim's servers can read the keys Signal sends to Flim.

## Non-goals

- Registering a new account.
- Importing message history from the phone. Chats start empty, and the user is told so before linking.
- Linking on one phone without a second screen. Signal only links by scanning with its camera.
- Several Signal accounts in one Flim.

## Notes

Read from Signal's public source on 2026-12-13:

- The server closes a linking connection after 90 seconds, and each connection has its own random address. If it drops, its code is dead and Signal's reply cannot be delivered.
- Signal's own apps show a new code every 45 seconds.
- Opening a `sgnl://linkdevice` address in Signal on iOS or Android only tells the user to go and scan the code.
- Signal's server uses its own certificate authority, so a web page cannot connect to it directly.

Design: [`008-linking.design.md`](008-linking.design.md)

## Verification

### Prove early

Check these on real devices or services as soon as the code allows, before building further on them.

- How long Flim can wait between Signal's reply and finishing the link. The helper's holding time must be shorter.
- Signal accepts linking connections that come from a server address.
- The full path on one iPhone: Flim, computer, Signal, back to Flim.

### core

- Tests: none yet

### ios

- Tests: none yet

### android

- deferred

### server

- Tests: none yet

### site

- Tests: none yet

## History

- 2026-12-13: proposed
- 2026-12-13: accepted
