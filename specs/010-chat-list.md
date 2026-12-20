---
id: 010
slug: chat-list
title: Chat list, search and new chat
kind: product
status:
  core: implementing
  ios: implementing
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
- Waiting: the nickname, the profile name and the username in a name (032 and the profile fetch); starting a chat with a username or phone number (lookup); a voice message's title in the list and search in transcripts (023); pins, mutes, archive and unread marks arriving from Signal (032: the columns are there). 
### ios

- Tests (2026-12-20, pass): `ChatListTests` (rows, previews, ordering, filters, search, time labels).
- Built: the list, search, new chat from contacts, pinned, muted, unread marks and requests.
- Not built: finding a person by username or phone number, and deleting a chat or message for oneself: the core cannot do either yet. Not run: the views are only syntax-checked here, and the snapshots and the real phone checks wait for step 4 on the Mac.

### android

- deferred

## History

- 2026-12-13: proposed
- 2026-12-13: accepted
- 2026-12-16: after the first link, Note to Self starts as the most recent chat, and no message is sent to put it there
- 2026-12-20: core implementing: chat list, drafts, Note to Self and search
- 2026-12-20: iOS written (part is built), not yet compiled on the Mac
