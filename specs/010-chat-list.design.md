---
decision: 010
slug: chat-list
created: 2026-12-13
---

# 010 — Chat list, search and new chat (design)

Companion to [`010-chat-list.md`](010-chat-list.md). **Replay-canonical** with that decision.

## Context

Boards: S10, S11, S12. Opening and closing a chat is decision 011.

## Product design

### The list (S10)

- **Header:** own picture (opens Settings), "Chats", the rainbow line.
- **Filters:** Unread, Groups, Requests. One at a time; tapping it again clears it. Requests is shown only when there are any.
- **Rows**, in one card: picture, name, time, two-line preview. Pinned chats first, then newest first.
- **Preview**, first match wins: "Draft:" and the text, message request, missed call, latest message. In groups the sender's first name comes first. Voice messages show a microphone and the title, or "Voice message" without one.
- **Unread:** a count, or a dot for a chat marked unread by hand. Muted chats show a mute icon, and their count is quieter.
- **Note to Self** is the chat with the user's own account, shown as an ordinary row.
- **First link.** When the link is complete, including any messages that arrived while linking, Note to Self's latest activity becomes that moment. The row shows that time and an empty preview, with no unread mark. Nothing is sent, and no preview text is invented. The time is kept, so a restart leaves the row where it is.
- **After that,** a message that arrives later sorts its own chat above it. A message in Note to Self replaces the time, and the chat rises with it. When no message remains, the first-link time is its activity again.
- Linking again to the same account keeps the existing order (decision 009). A pinned Note to Self stays in the pinned group, in Signal's pin order.
- **Archived chats** are not in the list, but search finds them. A new message brings the chat back to the list, unless the chat is muted and the user's Signal account is set to keep muted chats archived. An archived Note to Self stays out, the same as any other archived chat.
- **Holding a row** opens a menu: mark as read, delete.
- **Pinning, muting, archiving and marking as unread** are done in Signal. Flim shows them and follows changes (see decision 032).

### Names

The first one that exists is shown, everywhere in Flim:

1. the nickname the user gave the person in Signal
2. the name in the user's address book, from Signal's sync
3. the person's own profile name
4. their phone number, if Flim can see it
5. their username

Note to Self is the exception. Everywhere in Flim its title is Note to Self, in the user's language (decision 005).

### Bottom bar

Search field and the new chat button. They stay in place while the list scrolls.

### Search (S11)

- The field stays at the bottom, above the keyboard, with a close button.
- Results come in three groups: contacts, groups, messages. Message search covers text, captions, file names, and the titles, summaries and transcripts of voice messages.
- Searching happens on the phone. Nothing is sent anywhere.
- Tapping a message opens the chat at that message.

### New chat (S12)

- A sheet with search, "New group" (decision 014), "Find by username", "Find by phone number", and contacts from A to Z.
- Contacts come from Signal's sync. Flim does not ask for access to the phone's address book.
- Looking up a username or phone number uses Signal's own private lookup. If nobody is found, Flim says so and offers nothing more.

### Nothing here yet

When the list has no chats to show, it says new messages will appear here, and that older ones are in Signal. After the first link, Note to Self is already in the list.

## Open issues

_(none)_

## History

- 2026-12-13: first write
- 2026-12-13: said when archived chats return
- 2026-12-13: pinning, muting, archiving and marking as unread are done in Signal; added the order of names
- 2026-12-16: on the first link, Note to Self is given the time linking finished and then follows the normal order; its title is Note to Self; the empty-list line remains for when no chat is shown
