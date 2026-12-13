---
decision: 002
slug: shared-core
created: 2026-12-13
---

# 002 — Shared core (design)

Companion to [`002-shared-core.md`](002-shared-core.md). **Replay-canonical** with that decision.

## Context

Signal's servers speak a changing protocol, and the same rules have to run in three places on iOS: the app, the notification extension and a background task. Writing that twice, once per platform, would guarantee differences.

## Product design

### Who owns what

| Core (Rust) | Apps (Swift, Kotlin) |
|---|---|
| Linking, websocket and REST calls to Signal | Screens, navigation, accessibility |
| Encryption, sending, receiving, retries | Camera, microphone, audio and video playback |
| Contacts, groups, settings sync | Push registration, system notifications, background scheduling |
| Local database, search, disappearing messages | Secure key storage (Keychain, Keystore) |
| Chat timeline: what is shown, in what order, with which state | How each item looks |
| Flim data, doorbell tokens, relay calls | Speech and language models that belong to the OS |
| Voice brief rules, custom-server and Flim transcription calls | User-facing text (decision 005) |

- The core returns states and reasons, never finished sentences. The apps turn them into text.
- The apps hold no copy of chat state. They show what the core reports and send it actions.
- The core reaches platform services (key storage, OS speech) through small interfaces the app provides.

### Bindings

UniFFI generates the Swift and Kotlin interfaces. The interface is small and written for the apps, not a mirror of libsignal's types.

### Running in more than one process

- The app, the iOS notification extension and background tasks open the same database, in storage they share.
- Only one of them fetches from Signal at a time, guarded by a lock that is released if its holder dies. The others wait or leave it to the holder.
- No process holds a database lock while it is being suspended. iOS stops apps that do.

### Fetching safely

1. Receive one message.
2. Decrypt it and store it, together with the changed encryption state, in one transaction.
3. Only then acknowledge it to Signal.

A message seen twice is recognised and ignored.

### Notification mode

The core has a reduced mode for the notification extension:

- It opens the database, fetches, decrypts, stores, and returns what to show.
- It does not transcribe, download media, update the search index beyond the new text, or sync contacts and groups.
- It handles one message at a time and may stop with the queue unfinished. The app completes it later.
- Peak memory must stay under **20 MB**, which leaves headroom below the roughly 24 MB at which iOS stops the extension. Every core release is measured against this.

### Logging

Logs never contain message content, names, phone numbers, keys or tokens. Account identifiers are shortened. Logs stay on the device (decision 019).

### Testing

- Core tests run against a fake Signal server and recorded message shapes, with no network.
- Live checks use dedicated test accounts, never someone's personal account.

### Licence check

From the first code on, every change is checked automatically for the licences of all dependencies, including indirect ones:

- **Permissive licences** that fit AGPL-3.0, such as MIT, BSD and Apache 2.0, pass.
- **GPL, LGPL and AGPL** fail, because they could close the route to the App Store (decision 030). So do unknown or missing licences.
- **libsignal and libsignal-service-rs** are listed as exceptions, by name. Their permissions are handled in decision 030. Adding another exception needs the project owner's approval.

The same check covers the apps and servers when they are added.

## Platform notes

- Path: `core/`, a Cargo workspace. Dependencies on libsignal and libsignal-service-rs are pinned to exact versions (decision 003).
- iOS: shipped to the app as an XCFramework. The shared storage is an app group container. The extension links the same library.
- Android: shipped as an AAR with the native libraries. `WorkManager` and the FCM handler use the same process model.
- Licence check: `cargo-deny` in CI for Rust, and a similar tool for Swift and Kotlin packages.
- Database: SQLite with full-database encryption.

## Open issues

_(none)_

## History

- 2026-12-13: first write
- 2026-12-13: added the licence check of dependencies, moved from decision 030
