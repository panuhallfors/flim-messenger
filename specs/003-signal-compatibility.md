---
id: 003
slug: signal-compatibility
title: Keeping up with Signal
kind: technical
status:
  core: implementing
  ios: accepted
  android: deferred
  site: accepted
created: 2026-12-13
amends: []
---

# 003 — Keeping up with Signal

## Intent

Signal changes its servers without notice to outside clients. Flim stays current on a fixed rhythm, and when it can no longer work, it tells the user plainly instead of failing silently.

## Acceptance

- [ ] When Signal no longer accepts this version of Flim, the user sees that an update is needed and how to get it. Messages already on the phone stay readable.
- [ ] When a newer version of Flim is available, the user is told without being interrupted.
- [ ] A message type Flim does not know never crashes the app, blocks other messages or disappears without a trace (decision 013).
- [ ] Flim identifies itself to Signal's servers as Flim, not as an official Signal app.

## Non-goals

- Working around a deliberate block by Signal.
- Supporting old Flim versions after Signal stops accepting them.
- Automatic updates.

## Notes

- signal-cli's README says official clients expire after about two months, after which the server may change incompatibly, and that older signal-cli releases may stop working.
- libsignal says its APIs may change without notice.

Design: [`003-signal-compatibility.design.md`](003-signal-compatibility.design.md)

## Verification

### Prove early

Check these on real devices or services as soon as the code allows, before building further on them.

- Linking and messaging work when Flim identifies itself as Flim. If Signal's server refuses unknown clients, stop and discuss: decision 001 rules out pretending to be an official app.

### core

- 2026-12-14: Signal answered a linking connection from a client calling itself Flim.
- 2026-12-16, with one iPhone account (also linked to Signal Desktop), through the command-line tool: linking as "Flim test" worked; a message sent from Flim appeared on the iPhone and Desktop, and a message written there arrived in Flim. Not yet checked: messages to and from another person's account.

### ios

- Tests: none yet

### android

- deferred

### site

- Tests: none yet

## History

- 2026-12-13: proposed
- 2026-12-13: accepted
- 2026-12-14: core implementing: the first slice, to check the assumptions above
