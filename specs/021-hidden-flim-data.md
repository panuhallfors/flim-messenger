---
id: 021
slug: hidden-flim-data
title: Hidden Flim data and knowing who uses Flim
kind: technical
status:
  core: accepted
created: 2026-12-13
amends: []
---

# 021 — Hidden Flim data and knowing who uses Flim

## Intent

Flim apps can tell each other small things inside ordinary end-to-end encrypted Signal messages, without anything showing in the official apps. This is how Flim knows who else uses it, and what decisions 022 and 023 build on.

## Acceptance

- [ ] People using official Signal apps see nothing from hidden data: no message, notification, unread mark or change to the chat's settings.
- [ ] After one message in either direction, two Flim users' apps know about each other.
- [ ] People with different versions of Flim, up to 6 months apart, still get each other's summaries and doorbell rings.
- [ ] Someone who stops using Flim is treated as an ordinary Signal user again after 90 days.
- [ ] Flim's servers are never asked whether somebody uses Flim.
- [ ] Strangers and blocked people learn nothing: Flim sends them no hidden data until the user has accepted the chat.

## Non-goals

- Showing the user who has Flim.
- A directory of Flim users.
- Hiding from contacts that the user runs Flim. A contact who looked at the raw messages could tell.

## Notes

Read from Signal's public source on 2026-12-13: the iOS, Android and Desktop apps all drop a message that has nothing to display, and do not reject unknown fields.

Design: [`021-hidden-flim-data.design.md`](021-hidden-flim-data.design.md)

## Verification

### Prove early

Check these on real devices or services as soon as the code allows, before building further on them.

- Hidden messages and the extra field on ordinary messages, with official apps on iOS, Android and Desktop, in a direct chat and a group, also on the sender's own devices: nothing in the chat, no notification, no unread mark, and the disappearing-message timer does not change.
- The largest message Signal's server accepts, so that the size limit below is safe.

### core

- Tests: none yet

## History

- 2026-12-13: proposed
- 2026-12-13: added working across versions
- 2026-12-13: accepted
