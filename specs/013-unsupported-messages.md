---
id: 013
slug: unsupported-messages
title: Messages Flim cannot show
kind: product
status:
  core: built
  ios: built
  android: deferred
created: 2026-12-13
amends: []
---

# 013 — Messages Flim cannot show

## Intent

When a message uses something Flim does not support, the user can see that something arrived and where to open it.

## Acceptance

- [ ] A message that Flim cannot show appears in the right place in the chat, says who sent it, and says it can be opened in Signal.
- [ ] Features Flim leaves out on purpose do not fill chats with placeholders.
- [ ] After an update that adds support, messages received earlier show properly where possible.

## Non-goals

- Supporting every Signal feature.

Design: [`013-unsupported-messages.design.md`](013-unsupported-messages.design.md)

## Verification

### core

- Tests (`core/flim-core`, 2026-12-20, pass): `d013_what_flim_cannot_show_is_a_placeholder_in_the_right_place`, `d013_a_message_needing_a_newer_version_is_a_placeholder`, `d013_what_is_left_out_on_purpose_leaves_nothing_in_the_chat`, `d013_a_pinned_message_is_a_quiet_line_and_no_news`, `d013_what_arrived_is_kept_and_shown_when_a_later_version_can`, `d013_what_was_kept_is_read_again_once_after_each_new_version`.
- What cannot be shown is kept encrypted with the message, read again once after each new version of the core, counted by feature in the log (no content), and removed with the message.
- Not decided here and so not built: a message that cannot be decrypted ("A message couldn't be read") after Signal's attempt to have it sent again: libsignal-service-rs does not send that request yet, so the core stores nothing and counts it as unreadable.
- Waiting for the apps: the placeholder's words and icon.

### ios

- Tests (2026-12-20, pass): `EventDescriptionTests` and `ConversationTests` (the placeholder and the quiet lines).
- Not built: the special wording for a message that could not be read. This decision asks for it only after Signal's retry has failed, and the core cannot send the retry request yet (the library has no sender for it in use here). A first attempt that wrote the line on any failed decryption was undone: a redelivered duplicate also fails to decrypt and would have shown a false line. Not run: the views are only syntax-checked here, and the snapshots and the real phone checks wait for step 4 on the Mac.

### android

- deferred

## History

- 2026-12-13: proposed
- 2026-12-13: accepted
- 2026-12-20: core built: placeholders, kept originals and reading them again
- 2026-12-20: iOS written (built), not yet compiled on the Mac
- 2026-12-20: the line for a message that could not be read is not built: it waits for the decryption retry request
- 2026-12-24: the retry request is outlined in specs/future/decryption-retry.md
