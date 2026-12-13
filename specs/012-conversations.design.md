---
decision: 012
slug: conversations
created: 2026-12-13
---

# 012 — Conversations (design)

Companion to [`012-conversations.md`](012-conversations.md). **Replay-canonical** with that decision.

## Context

Boards: S20, S23, S27, S43. The look of bubbles, header and composer is decision 006.

## Product design

### Timeline

- Own messages on the right, others on the left. In groups, others' messages have a picture and a coloured name.
- Messages close together from the same person are grouped. Dates separate days, and a line marks where unread messages start.
- A chat opens at the first unread message, otherwise at the end. A button returns to the latest one.
- Events such as a timer change or a new member are quiet centred lines.

### Writing

- Text and emoji, with several lines. Very long texts are sent the way Signal does it.
- Typing "@" in a group suggests members.
- Drafts are kept per chat, on this device.

### Actions on a message (S23)

Holding a message dims the rest and shows:

- **Reactions:** six common ones and a full picker. One reaction per person; choosing it again removes it.
- **Menu:** Reply, Forward, Copy, Select, Info, Delete. Own text messages also have Edit, within the limits Signal sets. Voice messages without a summary add "Make a summary", and own ones with a summary add "Share summary" (disabled if already sent) (decision 023).
- **Delete** removes the message for the user on all their devices. For own recent messages it also offers "Delete for everyone", within the limits Signal sets.
- **Select** picks several messages to forward or delete.
- **Info** shows when the message was sent, delivered and read, by whom in a group.

### Swipe to reply

- Dragging a message to the right starts a reply to it, the same as Reply in the menu. It works on the user's own messages too.
- A reply arrow appears as the message moves. A light haptic marks the point where letting go will reply. Letting go earlier springs the message back.
- Then the quote appears above the field, and the keyboard opens.
- **Going back wins at the screen edge.** A drag that starts in the system's back area goes back, on both edges on Android.
- Mostly vertical movement scrolls. Dragging along a voice message's waveform moves the playback (decision 017), so a reply swipe starts elsewhere on the bubble.
- Events, deleted messages and messages that have not been sent cannot be swiped, and Reply is not in their menu.
- With a screen reader, Reply is one of the message's actions. With reduced motion, the gesture works without the spring.

### Replies, edits and deletions

- A reply shows a short quote. Tapping it jumps to the original, or says that it is no longer there.
- An edited message says "Edited", and tapping that shows earlier versions.
- A message deleted for everyone leaves "This message was deleted".
- Reactions, edits and deletions that arrive before their message wait for it.

### Links (S27)

- Addresses are underlined and can be tapped.
- While writing, a preview of the first link appears above the field, and can be removed. The sender's phone fetches it directly from the linked page. Whoever runs that page can therefore see the sender's network address, but not the message or who it is for.
- Only `https` addresses are fetched, also after a redirect, and never ones on the local network. No cookies are sent or kept, and the size and time are limited. If it fails, there is no preview and the link is sent as it is.
- The receiver never contacts the linked page: the preview comes with the message.
- Previews can be turned off in Flim's Settings (decision 019).

### Status and receipts

- Own messages show: sending, sent, delivered, read, failed.
- A failed message stays in place with "Not sent" and "Try again". It is retried by itself while there is a connection problem, for up to a day.
- Read receipts and typing indicators follow decision 019.

### Disappearing messages (S43)

- Set from contact or group info: Off, the common choices, or a custom time.
- In groups, the group's own rules decide who can change it.
- What happens when time runs out is decision 009.

### Changed safety numbers

Shown as an event in the chat. Sending to someone who had been verified needs a confirmation first (decision 015).

## Platform notes

- Core: builds the timeline, including grouping, unread line and message states. The apps draw it.

## Open issues

_(none)_

## History

- 2026-12-13: first write
- 2026-12-13: added swipe to reply
- 2026-12-13: link previews are fetched directly by the sender's phone; Signal's proxy is not meant for them
- 2026-12-13: link previews have a switch in Flim
- 2026-12-13: added "Make a summary"
