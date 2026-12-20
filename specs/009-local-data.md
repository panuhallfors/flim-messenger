---
id: 009
slug: local-data
title: Data on the phone
kind: product
status:
  core: built
  ios: built
  android: deferred
created: 2026-12-13
amends: []
---

# 009 — Data on the phone

## Intent

Messages on the phone are encrypted, vanish when they should, and are removed when the user unlinks Flim.

## Acceptance

- [ ] Messages and media stored by Flim cannot be read by copying its files off the phone.
- [ ] Flim's messages are not included in phone or cloud backups.
- [ ] A disappearing message vanishes from Flim on time, including its media, transcript and summary, also if the app was closed at that moment.
- [ ] When the user unlinks Flim in Flim, everything is removed from the phone, and the device disappears from Signal's list.
- [ ] When Flim has been unlinked from elsewhere, the user is told, can still read what is on the phone, and can link again or delete it all.

## Non-goals

- A separate passcode or face lock for Flim.
- Backing up or exporting chats.
- Protection against someone who controls an unlocked phone.

Design: [`009-local-data.design.md`](009-local-data.design.md)

## Verification

### core

- Tests (`core/flim-core`, 2026-12-20, pass): `d009_the_database_is_encrypted_and_opens_only_with_its_key`, `d009_erasing_leaves_no_account_or_messages`.
- Disappearing messages: `d009_a_received_timer_starts_when_the_message_is_read_here`, `d009_reading_starts_only_the_timers_up_to_the_message_read`, `d009_a_message_read_on_another_device_starts_its_timer`, `d009_only_the_users_own_devices_can_say_a_message_was_read`, `d009_a_message_the_user_sent_elsewhere_runs_from_when_it_was_sent`, `d009_what_expired_while_flim_was_closed_is_gone_before_anything_is_shown`.
- Unlinked from elsewhere: `d009_a_refusal_that_means_unlinked_is_remembered_and_nothing_else_is` (against the fake Signal server; the device stays readable, does not try again, and unlinking in Flim then only erases), `d009_a_device_signal_removed_keeps_its_chats_and_can_be_erased`, `d009_linking_again_to_the_same_account_keeps_the_chats`, `d009_linking_to_another_account_asks_first_and_erases_only_if_agreed`, `d009_a_device_still_in_use_cannot_be_linked_again`.
- Waiting for later decisions: media files and the transcript, title and summary of a voice message go with an expired message (016, 023); the relay registration is removed when Flim is unlinked (022). Waiting for the phone: the Keychain item, the backup exclusion, and the banner (ios).
- The database schema was changed in place, since no release exists: a database made by an earlier build of the proof app must be erased (unlink, or delete the app).
- After a review (2026-12-20, pass): `d009_a_registration_that_could_not_be_removed_is_removed_later_also_after_erasing`; the timer of a sent message runs from when it is sent, not while it waits; erasing also removes the files.
- Media files (2026-12-20, pass): `d009_each_file_is_kept_encrypted_with_a_key_of_its_own`, `d009_a_decrypted_copy_lasts_only_while_it_is_open`, `d009_what_was_open_when_the_app_stopped_is_removed_when_it_starts_and_not_before`. What can only read a file, such as a video player, gets a decrypted copy that is removed when it is closed, with its message, or when the app next starts.

### ios

- Tests (2026-12-20, pass): `AppModelTests` (start, unlink, delete everything, the next expiry).
- Built: starting, unlinking from Settings, the banner for a device Signal removed, and removing the transcription keys with everything else. Not run: the views are only syntax-checked here, and the snapshots and the real phone checks wait for step 4 on the Mac.

### android

- deferred

## History

- 2026-12-13: proposed
- 2026-12-13: accepted
- 2026-12-14: core implementing: the first slice, to check the assumptions above
- 2026-12-20: core built: disappearing messages, and a device that Signal removed
- 2026-12-20: review fixes in the core; media files are encrypted, each with its own key
- 2026-12-20: iOS written (built), not yet compiled on the Mac
