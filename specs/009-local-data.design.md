---
decision: 009
slug: local-data
created: 2026-12-13
---

# 009 — Data on the phone (design)

Companion to [`009-local-data.md`](009-local-data.md). **Replay-canonical** with that decision.

## Context

Flim is the only copy of what it has received since linking. Signal has its own copy on the main device.

## Product design

### Storage

- One encrypted database for messages, contacts, groups, keys and briefs. Media files are encrypted separately, each with its own key.
- The database key is random, made on the phone, and kept in the phone's secure key storage. It never leaves the phone.
- The key is available after the first unlock since a restart, so notifications work while the phone is locked. Before that, only the generic notification can be shown (decision 022).
- Storage is excluded from backups. On a new phone, the user links again.

### Disappearing messages

- The chat's timer applies as in Signal. For received messages it starts when they are read, on this or any other of the user's devices. For sent messages it starts when they are sent.
- Expired messages are removed when their time comes. If Flim was not running, they are removed before anything is shown.
- A voice message's transcript, title and summary go with it. So do search entries and any visible notification.

### Deleting

- Deletions made on the user's other devices are followed, and deletions made in Flim are sent to them.
- Deleted content is removed for good, not hidden.

### Unlinking from Flim

Settings › "Unlink this device" explains what is removed and asks to confirm. Then Flim:

1. removes its doorbell tokens and registration from the relay (decision 022)
2. removes itself from the Signal account
3. erases all local data and keys, and returns to the welcome screen

If step 2 cannot be done because there is no connection, the erasing still happens, and the user is told to check Signal's list of linked devices. If step 1 cannot be done, Flim keeps only what it needs for removing the registration, and does it as soon as there is a connection. The transcription invitation code is not part of that: it is erased with the other keys.

### Unlinked from elsewhere

Signal removes a linked device when the user does so on their phone, and also by itself when the device has not connected for 45 days (Signal's server source, read on 2026-12-13). Fetching in the background counts as connecting.

- Flim shows a banner that cannot be dismissed: "Flim is no longer linked to your Signal account", with "Link again" and "Delete everything".
- As soon as Flim notices, also in the notification extension, it removes its registration from the relay (decision 022), so that no empty notifications follow. Linking again to the same account registers the same tokens again.
- Chats can be read but not written to, and no notifications arrive.
- Linking again to the **same** account keeps the chats. Linking to a different account erases them first, after a confirmation.

## Platform notes

- iOS: Keychain item available after first unlock, this device only, shared with the extension through the access group. Files use the matching data protection class.
- Android: key wrapped by the Keystore, and backup turned off in the manifest.

## Open issues

_(none)_

## History

- 2026-12-13: first write
- 2026-12-13: gave the time after which Signal unlinks an unused device
- 2026-12-13: the relay registration is removed also when Flim is unlinked from elsewhere, or later if there is no connection
- 2026-12-16: unlinking drops the local Flim transcription invitation code; there is no server sign-out (decision 027)
