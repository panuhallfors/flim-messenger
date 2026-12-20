---
id: 003
slug: signal-compatibility
title: Keeping up with Signal
kind: technical
status:
  core: built
  ios: built
  android: deferred
  site: built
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
- Tests (`core/flim-core`, 2026-12-20, pass): `d003_a_refusal_by_signal_is_told_apart_from_a_fault_on_its_side` (401 means unlinked, 499 means update required, other refusals and no answer mean unreachable), `d003_failures_that_are_not_about_signal_are_not_problems`, `d003_the_version_file_decides_whether_an_update_is_available_or_required`, `d003_a_file_or_version_that_cannot_be_read_is_an_error_not_a_guess`, `d003_the_file_is_read_at_most_once_a_day_and_the_request_names_no_one`.
- The version file's format is `{"ios": {"newest": "0.3.0", "oldest": "0.2.0"}, "android": {…}}` (`core/flim-core/src/updates.rs`). The site (decision 028) produces it. Whether the phone has a network at all is for the app to tell, so the core reports one reason, "unreachable", for "waiting for network" and "can't reach Signal".

### ios

- Tests (2026-12-20, pass): `UpdateTests` (version file read through the core, the quiet note, the note that stays dismissed, sending off when too old).
- Built: the check at start, a dismissible note, the quiet row in Settings, a banner that cannot be dismissed, and sending off with saved messages readable.
- Not built: the quiet "Waiting for network" and "Can't reach Signal" lines. Not run: the views are only syntax-checked here, and the snapshots and the real phone checks wait for step 4 on the Mac.

### android

- deferred

### site

- Tests (2026-12-20, pass): `d003_the_version_file_names_the_newest_and_oldest_working_version` (the site's `versions.json` after a build) and, in the core, `d003_the_version_file_of_the_site_is_one_the_core_reads_and_the_app_is_current`.
- Built: `/versions.json`, for iOS. The Android entry comes with its decision. It is updated by hand when a build can be downloaded.

## History

- 2026-12-13: proposed
- 2026-12-13: accepted
- 2026-12-14: core implementing: the first slice, to check the assumptions above
- 2026-12-20: core built: the reasons Signal cannot be used, and the daily version check
- 2026-12-20: site built: the version file
- 2026-12-20: iOS written (built), not yet compiled on the Mac
