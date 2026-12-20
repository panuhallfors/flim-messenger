---
id: 015
slug: trust-and-requests
title: Message requests, blocking and safety numbers
kind: product
status:
  core: implementing
  ios: built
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
- Tests (2026-12-20, pass): `d015_a_first_message_from_someone_unknown_waits_for_approval`, `d015_a_group_the_user_is_in_is_not_a_request`, `d015_answering_a_request_on_another_device_applies_here` (accept, delete and block from another device, and only from the user's own), `d015_there_is_a_number_to_compare_once_there_is_a_key`, `d015_a_scanned_code_that_matches_verifies_and_one_that_differs_does_not`, `d015_a_changed_number_is_a_line_and_withdraws_the_mark`, `d015_a_message_to_a_person_whose_verified_number_changed_waits_for_a_confirmation`, `d015_a_person_who_was_never_verified_needs_no_confirmation`.
- Built: requests as a chat state, accepting, deleting and blocking sent to the user's other devices (the library's message request response), the block list and unblocking, safety numbers with verifying and the notice and confirmation when a number changes.
- Waiting for a second test account: whether accepting, blocking and unblocking take effect in Signal, and whether the safety number equals the official app's (the number is made with version 2 and the account identifiers' 16 bytes; if they differ, the identifier bytes are what to change). Both are in `MANUAL-TESTS.md`.
- Waiting for other decisions: no read receipt, typing indicator, preview or download before a request is accepted (019 and 016 do the sending; the core sends none yet); removing the doorbell token on blocking (022); leaving a blocked group (014); the person's name and groups in common on the request (010's names).

### ios

- Tests (2026-12-20, pass): `TrustTests`, `QRPayloadTests` (requests, accepting, blocking, the safety number and its scanning, the block list, sending after a change).
- Built: the request bar, the blocked bar, the safety number screen with scan, and the list of blocked people in Settings. Known limit: a blocked group is in the list only if the phone knows it. Not run: the views are only syntax-checked here, and the snapshots and the real phone checks wait for step 4 on the Mac.

### android

- deferred

## History

- 2026-12-13: proposed
- 2026-12-13: added a list of blocked people
- 2026-12-13: added checking that blocking and accepting reach Signal
- 2026-12-13: accepted
- 2026-12-14: core implementing: the first slice, to check the assumptions above
- 2026-12-20: core: message requests as a state, answers from and to other devices, safety numbers
- 2026-12-20: iOS written (built), not yet compiled on the Mac
