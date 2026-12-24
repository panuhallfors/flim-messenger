---
id: 010
slug: chat-list
title: Chat list, search and new chat
kind: product
status:
  core: implementing
  ios: built
  android: deferred
created: 2026-12-13
amends: []
---

# 010 — Chat list, search and new chat

## Intent

The home screen is one calm list of chats, with search and new chat at the bottom where the thumb is.

## Acceptance

- [ ] The list shows every current chat with its latest activity, and makes clear what is unread, drafted, muted, pinned or waiting for approval.
- [ ] After Flim links for the first time, Note to Self is the most recent chat. Later messages from other chats pass it, and a new note brings it back up.
- [ ] After linking, the list can be used at once. It shows that sync is still going, and what to do if it takes long.
- [ ] A voice message shows its title in the list, once it has one.
- [ ] Search finds people, groups and messages, including what was said in voice messages.
- [ ] The user can start a chat with a contact, a username or a phone number.
- [ ] Pins, mutes and read state match the user's other Signal devices.

## Non-goals

- A tab bar, stories or a calls tab.
- Folders beyond the filters described here.
- Editing contacts.
- Sending a message, or inventing one, so that Note to Self appears in the list.

## Notes

- Note to Self is the chat with the user's own Signal account. Read on 2026-12-16: Signal Android lists a chat only when it contains a message, so an empty Note to Self is absent there ([signalapp/Signal-Android#8876](https://github.com/signalapp/Signal-Android/issues/8876), 2019-06-17). Flim still shows it when the list is created.

Design: [`010-chat-list.design.md`](010-chat-list.design.md)

## Verification

### core

- Tests (`core/flim-core`, 2026-12-20, pass): `d010_the_list_has_the_newest_chat_first_and_says_what_is_unread`, `d010_a_draft_shows_in_the_list_and_goes_when_it_is_sent`, `d010_note_to_self_starts_as_the_latest_chat_without_a_message`, `d010_a_note_replaces_the_time_of_note_to_self_and_lifts_it`, `d010_pinned_chats_come_first_and_archived_ones_are_not_listed`, `d010_search_finds_words_whatever_their_case_and_accents`, `d010_what_expired_cannot_be_found`.
- Built: the list with its filters, previews as data (the latest message and the draft), unread counts, Note to Self, drafts, and search of what was said on the phone (SQLite FTS5; nothing is sent anywhere).
- Built later the same day: names from the address book and the number (the main device's contacts file), and search of people and groups by name (`d010_contacts_from_the_main_device_give_the_chats_their_names`, `d010_search_finds_people_and_groups_by_name_and_what_was_said`).
- Waiting: the nickname, the profile name and the username in a name (032 and the profile fetch); a voice message's title in the list and search in transcripts (023); pins, mutes, archive and unread marks from Signal are read but not yet seen live (008).
- 2026-12-24: names come from the account's storage, and the core says whether the first sync is pending or slow (`d010_contacts_are_named_by_the_first_name_there_is`, `d010_the_first_sync_is_slow_after_a_while_and_then_done`).

### ios

- Tests (2026-12-20, pass): `ChatListTests` (rows, previews, ordering, filters, search, time labels).
- Built: the list, search, new chat from contacts, pinned, muted, unread marks and requests.
- Built later the same day: starting a group from New chat, and deleting a chat for oneself (also on the user's other devices). Not run: the views are only syntax-checked here, and the snapshots and the real phone checks wait for step 4 on the Mac.
- 2026-12-24: sync shows in the list and in New chat (S10b, S10c, S10d, S12b), and a group nothing was said in shows its members (`ChatListTests`). The views are only syntax-checked.
- 2026-12-24: finding by username and by phone number is built (`find`, `FindPersonTests`, `d010_a_chat_begun_by_phone_number_becomes_the_accounts`). Not seen live: either lookup, a first message to a number's identifier, and the two chats becoming one on the answer.

### android

- deferred

## History

- 2026-12-13: proposed
- 2026-12-13: accepted
- 2026-12-16: after the first link, Note to Self starts as the most recent chat, and no message is sent to put it there
- 2026-12-20: core implementing: chat list, drafts, Note to Self and search
- 2026-12-20: iOS written (part is built), not yet compiled on the Mac
- 2026-12-20: a chat is deleted for the user only, and a group can be started from New chat
- 2026-12-20: finding a person by username or number is not built, by the user's choice: Signal's phone book is the way
- 2026-12-24: the user asked for finding by username and phone number after all; built
- 2026-12-24: reviewed: an open chat with a number follows into the account's chat, and a new lookup finds it
- 2026-12-24: added showing sync in the list and in New chat; iOS back to accepted until it is built. Edited in place at the project owner's instruction
