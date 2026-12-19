---
id: 002
slug: shared-core
title: Shared core
kind: technical
status:
  core: built
  ios: implementing
  android: deferred
created: 2026-12-13
amends: []
---

# 002 — Shared core

## Intent

Everything that is not user interface lives in one Rust library shared by iOS and Android, so both behave the same and the iOS notification extension can reuse the same fetch-and-decrypt code.

## Acceptance

- [ ] The same account, messages and actions give the same result on iOS and Android, because the same code decides it.
- [ ] A message that arrives while the app is closed is fetched and decrypted by the same core in the iOS notification extension, without the system stopping it for using too much memory.
- [ ] App, extension and background task never corrupt or lose messages when they run close together.
- [ ] If any of them is stopped midway, no message is lost: it is fetched again next time.
- [ ] The core can be built and tested without a phone.
- [ ] A new dependency whose licence could close the route to the App Store is noticed before it is taken into use.

## Non-goals

- Sharing user interface code between platforms.
- A stable library for others to build on.
- Replacing Signal's protocol or crypto with our own.

## Notes

- Builds on [libsignal-service-rs](https://github.com/whisperfish/libsignal-service-rs) and [libsignal](https://github.com/signalapp/libsignal). [presage](https://github.com/whisperfish/presage) is a reference for how to use them, not a dependency: Flim owns its storage, sync and process model.
- presage's README describes a conflict between the OpenSSL that SQLCipher needs and the BoringSSL that libsignal uses, and a patched SQLite binding that avoids it.
- The 24 MB limit comes from Apple developer forum posts, not official documentation.

Design: [`002-shared-core.design.md`](002-shared-core.design.md)

## Verification

### Prove early

Check these on real devices or services as soon as the code allows, before building further on them.

- The core with its encrypted database links into both an iOS app and an Android library, with no OpenSSL/BoringSSL clash.
- Peak memory in the notification extension on a real iPhone, with one message, a long queue and a large group. If it does not fit, stop and amend decisions 020 and 022: their promise to show the real sender and text depends on it.

### core

- Tests (`core/flim-core`, 2026-12-20, pass), the last four against a fake Signal server (`core/fake-signal`, with Signal's queue rules and the library's real websocket client):
  - `d002_a_message_is_stored_and_seen_only_once`, `d002_a_message_that_cannot_be_stored_can_be_received_again`, `d002_an_unreadable_envelope_stores_nothing`
  - `d002_fetching_stores_every_message_and_then_acknowledges_it`
  - `d002_an_envelope_that_cannot_be_stored_stays_with_signal_until_it_can`
  - `d002_a_process_stopped_mid_fetch_loses_nothing_and_frees_the_lock`: a second process fetching is killed, and the next fetch stores every message exactly once.
  - `d002_only_one_process_fetches_at_a_time`: a second process, and the lock, find the first one fetching.
- The licence check (`cargo deny check licenses`) passes. The exceptions for the Signal crates were approved on 2026-12-16; the one for the database crypto provider waits for its author (decision 034).
- Not yet: the Android library.

### ios

- 2026-12-19, iPhone, development build: the core with its encrypted database builds and links into the app and the extension, with no OpenSSL clash. The app linked (through a link helper), fetched and sent.
- Extension memory, peak footprint: 3.4 MB (1 envelope), 3.6 MB (3), 4.2 MB (13, with one new message from another person), 4.2 MB (1 envelope, one new message). With a queue of 50 messages (51 envelopes, sent to Note to Self, so 0 new): 3.5 MB. All far under 20 MB.
- Not yet: a large group, and the Android library.

### android

- deferred

## History

- 2026-12-13: proposed
- 2026-12-13: added the licence check of dependencies, moved from decision 030
- 2026-12-13: accepted
- 2026-12-14: core and ios implementing: the first slice, to check the assumptions above
- 2026-12-20: core built: tests against a fake Signal server, including a process stopped mid-fetch and two processes at once
