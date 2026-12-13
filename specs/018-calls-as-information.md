---
id: 018
slug: calls-as-information
title: Calls as information
kind: product
status:
  core: accepted
  ios: accepted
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

- Tests: none yet

### ios

- Tests: none yet

### android

- deferred

## History

- 2026-12-13: proposed
- 2026-12-13: dropped call lengths
- 2026-12-13: accepted
