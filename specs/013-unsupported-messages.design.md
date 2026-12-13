---
decision: 013
slug: unsupported-messages
created: 2026-12-13
---

# 013 — Messages Flim cannot show (design)

Companion to [`013-unsupported-messages.md`](013-unsupported-messages.md). **Replay-canonical** with that decision.

## Context

Signal adds features often, and Flim is always somewhat behind. Signal marks messages that need a newer app with a required version.

## Product design

| What arrives | What Flim does |
|---|---|
| A message that requires a newer version than Flim knows | Placeholder |
| Payments, gift badges | Placeholder |
| Stickers | Shown as pictures. Flim cannot send them. |
| Call links | Shown as links |
| Stories and reactions to stories | Nothing |
| Pinned-message notices | A quiet event line: "Anni pinned a message" |
| Content with nothing to show | Nothing, not even unread. This is how hidden Flim data travels (decision 021). |
| A message that cannot be decrypted | "A message couldn't be read", after Signal's normal attempt to have it sent again has failed |

- **Placeholder:** a normal bubble with a quiet icon: "Flim can't show this message. Open Signal to see it."
- It counts as unread and notifies like any message. Its preview in the list is "Message".
- It can be replied to, reacted to and deleted.
- The original content is kept, encrypted, so a later version can show it. It is removed when the message is deleted or expires.

## Platform notes

- Core: unknown message types are counted in the local log by type, without content, to show what to support next.

## Open issues

_(none)_

## History

- 2026-12-13: first write
