---
id: 018
slug: calls-as-information
title: Calls as information
kind: product
status:
  core: built
  ios: built
  android: deferred
created: 2026-12-13
amends: []
---

# 018 — Calls as information

## Intent

Flim cannot make or take calls, but the user can see that someone is calling or has called, and use Signal for it.

## Acceptance

- [ ] Calls appear in the chat with who, when, voice or video, and whether they were missed.
- [ ] While a call rings and Flim is open, a quiet banner says who is calling and to use Signal.
- [ ] An old call never appears as ringing.
- [ ] Flim never rings, and never claims the user can answer in it.

## Non-goals

- Placing, answering or declining calls.
- Call links, beyond showing them as links.
- Opening the Signal app from the banner.

## Notes

- What it would take to support calls is in `specs/future/call-viability.md`.

Design: [`018-calls-as-information.design.md`](018-calls-as-information.design.md)

## Verification

### Prove early

Check these on real devices or services as soon as the code allows, before building further on them.

- Flim can tell that a group call has ended without joining it. If not, leave that event out.

### core

- Tests (2026-12-20, pass): `d018_a_call_that_rings_shows_in_the_banner_and_stops_after_a_minute`, `d018_an_old_call_never_rings`, `d018_a_caller_who_gives_up_leaves_a_missed_call_and_one_answered_elsewhere_does_not`, `d018_nobody_blocked_or_waiting_for_approval_makes_a_call_ring`, `d018_a_call_the_other_devices_handled_is_recorded_as_such`, `d018_a_call_answered_elsewhere_while_it_rings_stops_ringing_and_is_not_missed`, `d018_a_group_call_that_someone_started_is_one_line`.
- Built: call messages are received and never answered; ringing calls for the banner; lines for missed, answered and outgoing calls from what the user's other devices sync; group calls as one line.
- Not seen: "Group call ended" (the prove-early point: the group call update carries only the start, so that line is left out); real call messages from Signal.

### ios

- Tests (2026-12-20, pass): `SettingsTests` (the banner, its dismissal, the group form).
- Built: the banner over every screen. The call lines in the chat are decision 012's events. Not run: the views are only syntax-checked here, and the snapshots and the real phone checks wait for step 4 on the Mac.

### android

- deferred

## History

- 2026-12-13: proposed
- 2026-12-13: dropped call lengths
- 2026-12-13: accepted
- 2026-12-20: core built
- 2026-12-20: iOS written (built), not yet compiled on the Mac
