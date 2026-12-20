---
id: 027
slug: flim-transcription
title: Flim's transcription service
kind: technical
status:
  core: built
  server: built
created: 2026-12-13
amends: []
---

# 027 — Flim's transcription service

## Intent

When the user has chosen Flim's service (decision 024), it makes the title, summary and transcript on servers in the EU with strict zero-data retention. Access is by invitation code only.

## Acceptance

- [ ] With Flim's service in use, every brief comes from it, and the user needs no key or technical knowledge beyond the invitation code.
- [ ] A valid invitation code turns the method on. A bad or revoked one is refused.
- [ ] Nothing about the voice message is kept after the answer has been given.
- [ ] The service does not know which Signal account the user has, and does not collect email addresses.
- [ ] Invitation codes can be generated, revoked or removed outside the app.

## Non-goals

- The setup screens (decision 024) and how briefs are shown and shared (decision 023).
- Selling subscriptions, plans, promo codes or in-app purchases.
- Uninterrupted service.

Design: [`027-flim-transcription.design.md`](027-flim-transcription.design.md)

## Verification

### core

- The app's side of the service is in `core/flim-brief` (`service`): one request with the audio, the context and the code, and the failures of the table in the design. Tests (2026-12-20, pass): `d027_a_valid_code_gets_a_brief_made_through_cortecs_with_flims_own_key`, `d027_an_unknown_or_revoked_code_is_refused_and_the_check_tells_which`.

### server

- Tests (2026-12-20, pass, against a real PostgreSQL and a faked Cortecs): `d027_a_valid_code_gets_a_brief_made_through_cortecs_with_flims_own_key`, `d027_an_unknown_or_revoked_code_is_refused_and_the_check_tells_which`, `d027_a_revoked_code_stays_revoked_and_a_removed_one_is_unknown`, `d027_the_same_code_works_on_more_than_one_phone`, `d027_a_voice_message_over_30_minutes_is_refused_as_too_long`, `d027_one_source_may_not_ask_over_and_over`, `d027_only_hashes_of_codes_are_kept_and_nothing_about_a_brief`.
- Built: `servers/transcription/` with the admin commands `generate`, `revoke <id>` and `remove <id>`, and no access log. Source addresses are only in memory for the limit, so none are logged.
- Not run: against Cortecs itself, the kubectl Job, the backups and the database service (decision 007). The routing fields `preference`, `eu_native` and `allow_zero_data_retention` are sent with the summary request as the Cortecs documentation describes; the transcription request carries none, so zero data retention for it must be set for the whole project at Cortecs. The service has a prompt of its own (`SYSTEM_MESSAGE` in `servers/transcription/src/cortecs.rs`), separate from the one for custom servers in the shared library. Its words start the same as decision 025's, and a test checks that the service sends its own.
- After a review (2026-12-20, pass): `d027_the_length_of_a_recording_is_read_from_the_recording`.

### server

- Tests: none yet

## History

- 2026-12-13: proposed
- 2026-12-13: accepted
- 2026-12-16: invitation codes instead of email accounts and plans; no paid transcription
- 2026-12-20: core and server built
- 2026-12-20: the length of a recording is read from the recording itself
