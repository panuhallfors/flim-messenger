---
id: 035
slug: listener
title: One open connection while Flim is open
kind: product
status:
  core: built
  ios: built
  android: deferred
created: 2026-12-20
amends: [020, 022]
---

# 035 — One open connection while Flim is open

## Intent

While Flim is on the screen, new messages, reactions and receipts appear at once over one connection that stays open, and Flim uses no more battery for it than a normal messenger.

## Acceptance

- [x] A message sent to the user while Flim is open appears in a few seconds, in the chat and the chat list, and notifies as decision 020 says.
- [x] After the network is lost and comes back, Flim is connected again by itself and nothing that arrived meanwhile is missed.
- [x] When Flim leaves the screen it lets go of the connection at once. The background refresh and the notification extension work as before.
- [x] When Signal no longer accepts the device or the version, Flim stops trying and says so as decision 009 does.
- [ ] One hour open and idle costs no more battery than the same hour with Signal's own app open.

## Non-goals

- Listening in the background. iOS does not allow it, and the doorbell (decision 022) stays.
- Sending from the listening connection. Sending still opens its own.

## Notes

- Signal keeps one connection per device and ends the older when a new one opens. Signal's own apps listen in the same way while open.

Design: [`035-listener.design.md`](035-listener.design.md)

## Verification

### Prove early

- While the app listens, sending a message opens a second connection and Signal ends the first. The listener must come back by itself and miss nothing. Tested against the fake server, not against Signal.

### core

- Tests: `core/flim-core/src/tests/listen.rs` (`d035_*`), `core/fake-signal` (`drop_connections`).
- Built: listening, reconnecting, stopping, ending for a refused device or version. Not run against live Signal.

### ios

- Tests: `ios/FlimKit/Tests/FlimKitTests/RefreshTests.swift` (`035 listening`, `035 the extension while the app listens`).
- Built: the model, the app's start and stop with the screen, the extension reading the database when the app listens. Views are only syntax-checked here.
- Not measured: battery (the last acceptance bullet, `MANUAL-TESTS.md`).

### android

- deferred

## History

- 2026-12-20: proposed and accepted
- 2026-12-20: written in the core and in iOS (built), not yet compiled on the Mac
