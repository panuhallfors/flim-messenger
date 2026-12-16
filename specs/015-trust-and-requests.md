---
id: 015
slug: trust-and-requests
title: Message requests, blocking and safety numbers
kind: product
status:
  core: implementing
  ios: accepted
  android: deferred
created: 2026-12-13
amends: []
---

# 015 — Message requests, blocking and safety numbers

## Intent

The user decides who can reach them, and can check that they are talking to the right person.

## Acceptance

- [ ] A first message from someone unknown waits for approval, and the sender cannot tell that it has been seen.
- [ ] Accepting, deleting and blocking in Flim apply on all the user's devices.
- [ ] The user can see everyone they have blocked, also people blocked in Signal, and unblock them.
- [ ] The user can compare safety numbers, mark a person as verified, and sees a clear notice when a number changes.

## Non-goals

- Reporting spam to Signal.
- Any separate trust system for Flim users.

Design: [`015-trust-and-requests.design.md`](015-trust-and-requests.design.md)

## Verification

### Prove early

Check these on real devices or services as soon as the code allows, before building further on them.

- Accepting, blocking and unblocking in Flim take effect in Signal on iPhone and Android, also for someone whose chat has been deleted. They are sent as a sync message to the user's other devices, which libsignal-service-rs supports (read on 2026-12-13).

### core

- Tests (2026-12-14, pass): `d015_a_blocked_sender_is_not_stored`, `d015_the_list_is_not_replaced_before_it_has_arrived`.
- 2026-12-16: asking the main device for the block list and reading its answer worked (one entry).
- Waiting for a second test account: whether accepting, blocking and unblocking take effect in Signal.

### ios

- Tests: none yet

### android

- deferred

## History

- 2026-12-13: proposed
- 2026-12-13: added a list of blocked people
- 2026-12-13: added checking that blocking and accepting reach Signal
- 2026-12-13: accepted
- 2026-12-14: core implementing: the first slice, to check the assumptions above
