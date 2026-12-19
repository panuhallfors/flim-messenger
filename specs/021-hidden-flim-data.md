---
id: 021
slug: hidden-flim-data
title: Hidden Flim data and knowing who uses Flim
kind: technical
status:
  core: built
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
- Tests (2026-12-20, pass): `d021_a_person_is_a_flim_user_for_90_days_after_their_latest_message_with_the_field`, `d021_a_group_uses_flim_only_if_every_other_member_does`, `d021_the_first_message_with_the_field_is_answered_once_and_the_next_is_not`, `d021_a_chat_where_the_field_was_not_sent_for_60_days_is_answered_again`, `d021_an_automatic_answer_is_never_answered`, `d021_nobody_is_answered_who_is_waiting_for_approval_or_blocked`, `d021_an_answer_in_a_group_waits_and_is_skipped_if_the_user_wrote_meanwhile`.
- Built: the 90-day rule, the group rule, automatic answers (first message, or nothing sent for 60 days; random wait in groups; skipped if the user wrote; never answered; nothing to requests or blocked people), and the token of the chat in the field.
- Waiting for live Signal: sending the answers (the fake server does not take sends), and the checks above with another person's account and Android. The parts for voice briefs (decision 023) are not here.

## History

- 2026-12-13: proposed
- 2026-12-13: added working across versions
- 2026-12-13: accepted
- 2026-12-14: core implementing: the first slice, to check the assumptions above
- 2026-12-20: core built: the 90-day rule, automatic answers, the doorbell token
