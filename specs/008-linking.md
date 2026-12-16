---
id: 008
slug: linking
title: Linking to a Signal account
kind: product
status:
  core: implementing
  ios: accepted
  android: deferred
  server: implementing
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

- Written: linking directly, and finishing a link from a reply someone else collected. Not yet run against a test account.

### ios

- Tests: none yet

### android

- deferred

### server

- Tests (`servers/link-helper`, 2026-12-14, pass): `d008_the_reply_is_handed_over_once_to_the_holder_of_the_token`, `d008_the_newest_address_is_given`.
- 2026-12-14: the helper got a linking address from Signal, from a development machine. Not yet checked from a data centre.
- Not yet: pairing with the page, limits per source address.

### site

- Tests: none yet

## History

- 2026-12-13: proposed
- 2026-12-13: accepted
- 2026-12-14: core and server implementing: the first slice, to check the assumptions above
