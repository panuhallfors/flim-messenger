---
id: 019
slug: settings
title: Settings
kind: product
status:
  core: built
  ios: built
  android: deferred
created: 2026-12-13
amends: []
---

# 019 — Settings

## Intent

Settings hold what is about Flim itself, and the list of blocked people. Everything else is managed in Signal.

## Acceptance

- [ ] All settings fit on one page, with transcription first.
- [ ] The user can choose light, dark or the phone's own appearance.
- [ ] The user can turn reaction notifications, read receipts, typing indicators and link previews on and off for Flim, without changing their other devices.
- [ ] The user can see and unblock the people and groups they have blocked.
- [ ] It is clear which things are changed in Signal instead.
- [ ] The user can save a log file to send when something goes wrong, and see beforehand what it does not contain.

## Non-goals

- Editing the profile, other privacy settings or other linked devices.
- Notification sounds and previews. They follow the phone's settings.

Design: [`019-settings.design.md`](019-settings.design.md)

## Verification

### core

- Tests (2026-12-20, pass): `d019_everything_is_off_until_the_account_says_and_then_it_follows_the_account`, `d019_a_choice_here_beats_the_account_and_going_back_follows_it_again`, `d019_with_read_receipts_off_the_user_does_not_see_others_either`, `d019_typing_shows_for_a_few_seconds_and_only_if_the_user_has_it_on`, `d019_nobody_waiting_for_approval_shows_as_typing`, `d019_the_log_covers_the_last_days_and_older_files_go`, `d002_no_log_line_names_what_must_not_be_logged`.
- Built: the switches and their effect (read receipts sent and seen, typing sent and shown, link previews fetched), following the account's own values until changed, the voice summary choice (stored), the log file of the last days.
- Built later the same day: the user's own name and picture, fetched from Signal and kept (`own_profile`, `refresh_own_profile`; `d019_*` in `tests/settings.rs`).
- Waiting for the app: the page, appearance, the share sheet and the text before it. Transcription rows follow decisions 023 and 024. Blocked people: decision 015.

- 2026-12-24: the app had never started the log, so the file was empty. It is started now, and takes only the core's own lines, since the libraries log full account identifiers (`d019_the_log_takes_only_the_cores_own_lines`). Not yet seen on the Mac.

### ios

- Tests (2026-12-20, pass): `SettingsTests` (switches that follow the account until changed, appearance, the log file).
- Built: the page with transcription, appearance, reactions, receipts, typing, link previews, blocked, about, the log file with its explanation, and unlink.
- Built later the same day: the profile row with the user's name and picture from Signal, shown from what is kept and then replaced by what Signal has. No username: it lives only in Signal's storage service (032). Not run: the views are only syntax-checked here, and the snapshots and the real phone checks wait for step 4 on the Mac.

### android

- deferred

## History

- 2026-12-13: proposed
- 2026-12-13: added link previews to the settings
- 2026-12-13: added the list of blocked people
- 2026-12-13: the intent mentions the list of blocked people
- 2026-12-13: accepted
- 2026-12-20: core built
- 2026-12-20: iOS written (part is built), not yet compiled on the Mac
- 2026-12-20: the user's own name and picture shown in settings
