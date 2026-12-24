---
id: 012
slug: conversations
title: Conversations
kind: product
status:
  core: implementing
  ios: built
  android: deferred
created: 2026-12-13
amends: []
---

# 012 — Conversations

## Intent

Everyday text conversation works in Flim the way Signal users expect, in direct chats and groups.

## Acceptance

- [ ] Text, replies, reactions, edits and deletions sent from Flim look right in the official apps, and the other way round.
- [ ] The user can see whether a message is on its way, sent, delivered or read, and can retry one that failed.
- [ ] Everything the user sends or reads in Flim is reflected on their other devices.
- [ ] Links can be tapped and show a preview.
- [ ] The user can set how long messages last in a chat.
- [ ] A message written without a connection is sent when the connection returns.

## Non-goals

- Attachments and media (decision 016), voice messages (decision 017), group management (decision 014).
- Text formatting tools. Formatting made by others is shown.
- Scheduled messages, pinned messages and chat colours.

Design: [`012-conversations.design.md`](012-conversations.design.md)

## Verification

### core

- Tests (`core/flim-core`, 2026-12-20, pass): `d012_a_reply_shows_the_message_it_answers`, `d012_a_reply_cannot_be_written_to_what_is_not_there`, `d012_each_person_has_one_reaction_and_can_change_or_remove_it`, `d012_a_reaction_that_arrives_first_waits_for_its_message`, `d012_an_edit_replaces_the_text_and_keeps_the_earlier_ones`, `d012_an_edit_that_arrives_first_waits_for_its_message`, `d012_an_edit_from_someone_else_changes_nothing`, `d012_a_message_deleted_for_everyone_leaves_only_its_place`, `d012_a_deletion_that_arrives_first_waits_for_its_message`, `d012_only_the_author_can_delete_a_message_for_everyone`, `d012_a_message_goes_through_sending_sent_delivered_and_read`, `d012_a_message_that_failed_can_be_tried_again`, `d012_a_message_written_without_a_connection_waits_and_keeps_its_place`, `d012_the_timer_of_a_chat_is_kept_in_the_messages_written_in_it`, `d012_a_timer_change_that_changes_nothing_is_no_line`, `d012_the_user_changing_the_timer_is_a_line_and_applies_to_new_messages`, `d012_a_preview_that_came_with_a_message_is_kept_and_nothing_is_fetched`, the link preview rules (`d012_a_preview_is_made_for_the_first_https_link_only`, `d012_nothing_on_the_local_network_is_fetched`, `d012_a_link_to_the_local_network_or_without_https_gets_no_preview`, `d012_the_preview_takes_what_the_page_says_about_itself`), and the timeline (`d012_the_timeline_groups_messages_and_marks_days_and_the_first_unread`, `d012_a_chat_with_nothing_unread_opens_at_the_end`).
- Built: receiving and sending text, replies, reactions, edits, deletions, states and receipts, waiting messages, the chat timer, link previews fetched by the phone, the timeline, and telling the other devices what was read (`messages_read`).
- Built later the same day: deleting a message or a chat for the user only, told to the user's other devices and applied when they tell it (`d012_*` in `tests/deletion.rs`), and forwarding (see 016).
- Waiting: sending checked against the official apps and the other devices (a second account, `MANUAL-TESTS.md`); the real fetch of a link preview from a page (only the refusals are tested); formatting and mentions from others (body ranges are not stored yet); the preview's picture (016); typing indicators and read receipts to others (019); the group's own rules for who may change the timer (014); retrying by itself while there is a connection problem (the core keeps the message waiting and tries when `send_waiting` is called; the app calls it when the connection returns).
- After a review (2026-12-20, pass): `d012_a_lost_connection_while_sending_is_not_a_failed_message`, `d012_what_was_read_without_a_connection_is_kept_to_be_told_later`, `d012_a_message_deleted_for_everyone_takes_its_files_and_preview_with_it`.

### ios

- Tests (2026-12-20, pass): `ConversationTests` (timeline, replies, reactions, edits, deletes, links, receipts, typing, timers, drafts).
- Built: the conversation view, the composer, the message menu and swipe to reply. Built later the same day: Forward and Delete for me in the message menu. Not run: the views are only syntax-checked here, and the snapshots and the real phone checks wait for step 4 on the Mac.

### android

- deferred

## History

- 2026-12-13: proposed
- 2026-12-13: accepted
- 2026-12-20: core implementing: conversations, link previews and the timeline
- 2026-12-20: review fixes in the core
- 2026-12-20: iOS written (built), not yet compiled on the Mac
- 2026-12-20: delete for me and forwarding added to the core and iOS
- 2026-12-24: a partial delete made on another device follows the order of arrival here, not the sender's clock
