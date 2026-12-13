---
decision: 019
slug: settings
created: 2026-12-13
---

# 019 — Settings (design)

Companion to [`019-settings.md`](019-settings.md). **Replay-canonical** with that decision.

## Context

Board: S60. Some of the rows below were added after it was drawn (decision 006).

## Product design

| Section | Rows |
|---|---|
| Profile | Picture, name, username. "Edited in Signal". Not a button. |
| Voice messages | **Transcription**, with the method in use (decision 024). **Send summaries to people without Flim**: Ask until the user has chosen, then On or Off (decision 023). |
| Appearance | Light, Dark, System |
| Notifications | **Reactions**: when someone reacts to your message |
| Privacy | **Read receipts** ("If off, you won't see others' either"), **Typing indicators**, **Link previews** ("Your phone contacts the linked page to make a preview"), **Blocked**, with the number, opens the list (decision 015) |
| About | Version and updates (decisions 003, 004), source code and licences, privacy policy, **Save log file** |
| | **Unlink this device** (decision 009) |

Below Privacy: "Everything else is managed in Signal on your phone."

### Receipts, typing and link previews

- They start as they are set in the user's Signal account.
- Changing one here applies only to Flim. The list of blocked people is different: it belongs to the account, so changes there apply everywhere.
- Until the user changes one here, it follows the account.

### Reactions

On by default. Turning it off affects only notifications. Reactions are still shown.

### Log file

- Opens a short explanation, then the system's share sheet. Nothing is sent by itself.
- The log covers the last few days and contains no messages, names, numbers or keys (decision 002).

## Platform notes

- Values are kept in the core's database, except appearance, which the app needs before that is open.

## Open issues

_(none)_

## History

- 2026-12-13: first write
- 2026-12-13: added the Link previews switch
- 2026-12-13: added Blocked
- 2026-12-13: sending summaries to people without Flim starts as Ask
