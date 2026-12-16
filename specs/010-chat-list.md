---
id: 010
slug: chat-list
title: Chat list, search and new chat
kind: product
status:
  core: accepted
  ios: accepted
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

- Tests: none yet

### ios

- Tests: none yet

### android

- deferred

## History

- 2026-12-13: proposed
- 2026-12-13: accepted
- 2026-12-16: after the first link, Note to Self starts as the most recent chat, and no message is sent to put it there
