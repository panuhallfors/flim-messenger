---
decision: 015
slug: trust-and-requests
created: 2026-12-13
---

# 015 — Message requests, blocking and safety numbers (design)

Companion to [`015-trust-and-requests.md`](015-trust-and-requests.md). **Replay-canonical** with that decision.

## Context

Boards: S16, S40, S42. All of this state belongs to the Signal account and is synced.

## Product design

### Message requests (S16)

- The chat opens like any other, with a summary of the person (name, username, groups in common) and their message.
- In place of the composer: an explanation and **Block**, **Delete**, **Accept**.
- Until it is accepted: no read receipts, no typing indicator, no link previews, no media downloaded by itself, no Flim data sent (decision 021), and no transcription (decision 023).
- Group invitations work the same way, and name who invited the user.

### Contact info (S40)

- Picture, name, username or number. Quick actions: Message, Search.
- Disappearing messages, safety number, media.
- Groups in common. Block (Unblock if blocked) and Delete chat. Group info has the same for a blocked group.

### Blocking

- A blocked person's messages are not shown and do not notify. The chat stays, with "You blocked this person" and "Unblock" in place of the composer.
- Blocking also removes Flim's doorbell token for that person (decision 022).
- Blocking a group also leaves it.
- Unblocking asks to confirm. It says that the person can write to the user and call them again, or that the group can invite the user again. Messages sent while they were blocked do not appear, and unblocking a group does not rejoin it.

### Blocked list

Settings › Privacy › **Blocked** (decision 019), with the number of people and groups.

- People first, then groups, each from A to Z, with picture and name, or the phone number if there is no name.
- Each has "Unblock". Tapping the row itself opens contact or group info.
- It is the Signal account's own list, so people blocked in Signal are here too, and a change made here applies on all the user's devices.
- People stay in the list when their chat has been deleted.
- When empty: "You haven't blocked anyone."
- Blocking is done from a chat, a message request, or contact or group info, not from this list.

### Safety number (S42)

- A QR code and 60 digits, the same as in Signal.
- "Scan their code" compares by camera. A match marks the person as verified, and a mismatch is said clearly.
- The verified mark can be cleared.
- When a number changes, the chat shows an event line. If the person was verified, the mark is removed and the next message needs a confirmation.

## Platform notes

- Core: verification results from libsignal are never overridden or hidden by the apps.

## Open issues

_(none)_

## History

- 2026-12-13: first write
- 2026-12-13: added the list of blocked people and unblocking in contact info
- 2026-12-13: no Mute in contact info (decision 032)
