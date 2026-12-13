---
decision: 018
slug: calls-as-information
created: 2026-12-13
---

# 018 — Calls as information (design)

Companion to [`018-calls-as-information.md`](018-calls-as-information.md). **Replay-canonical** with that decision.

## Context

Boards: S55–S58. Signal sends call messages to every linked device, including Flim.

## Product design

### In the chat (S55, S56)

- A centred line with an icon: "Outgoing voice call", "Missed video call". Missed ones are in the critical colour.
- Group calls show two events: "Anni started a group call" and "Group call ended".
- Calls answered or declined on another device are recorded as such, not as missed.
- The length of a call is not shown. What Signal syncs to linked devices does not include it.
- A missed call counts as unread and appears in the chat list.

### While it rings (S57, S58)

- A banner over any screen: "Juho Lehtinen is calling · Use your Signal app to answer". For a ringing group call: "Group call in Climbing crew · Use your Signal app to join".
- It makes no sound and does not vibrate. It can be dismissed.
- It goes away when the call is answered elsewhere, ends, or after 60 seconds.
- A running group call that is not ringing shows no banner.
- People who are blocked or waiting for approval never cause one.

### While Flim is closed

Flim does not notify about a ringing call. A missed call gives one ordinary notification when Flim learns of it (decision 020).

### Old calls

A call message older than 60 seconds is never shown as ringing. It becomes a missed call, unless another device handled it.

## Platform notes

- Core: receives and acknowledges call messages, and never answers them. Flim does not tell Signal that it can take calls.

## Open issues

_(none)_

## History

- 2026-12-13: first write
- 2026-12-13: no call lengths: Signal does not sync them
