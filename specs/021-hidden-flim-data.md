---
id: 021
slug: hidden-flim-data
title: Hidden Flim data and knowing who uses Flim
kind: technical
status:
  core: implementing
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

- Tests (2026-12-14, pass): `d021_a_hidden_message_shows_nothing_and_marks_a_flim_user`, `d021_a_visible_message_with_the_field_is_an_ordinary_message`, `d021_newer_parts_are_skipped_and_wrong_fields_ignored`.
- The field is number 3546 of `DataMessage`.
- 2026-12-16, one iPhone account, messages to its own Note to Self: a hidden message showed nothing on the iPhone or in Signal Desktop. A message to oneself arrives as a sync message, so this is weaker evidence than a message from another person. Android not checked.
- 2026-12-16: Signal accepted a hidden message carrying 64 KiB in the field and refused 96 KiB. The limit of 32 KiB in the design is within what it accepts.
- Still to check: a message from another person's account, and Android.
- Not yet: automatic answers, the 90-day rule, groups where everyone uses Flim.

## History

- 2026-12-13: proposed
- 2026-12-13: added working across versions
- 2026-12-13: accepted
- 2026-12-14: core implementing: the first slice, to check the assumptions above
