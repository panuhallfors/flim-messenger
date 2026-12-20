---
id: 026
slug: on-device-transcription
title: Transcription on the phone
kind: technical
status:
  core: built
  ios: built
  android: deferred
created: 2026-12-13
amends: []
---

# 026 — Transcription on the phone

## Intent

When the user has chosen "On this device" (decision 024), the phone's own speech and language models make the title, summary and transcript, and nothing is sent anywhere.

## Acceptance

- [ ] With this method in use, the audio, transcript and surrounding messages never leave the phone to make a brief.
- [ ] It can be turned on only when the phone can both transcribe and summarise by itself, and is ready.
- [ ] If it cannot be turned on, the user sees why.
- [ ] If the phone stops being ready later, voice messages say so and can be tried again. The user is not sent back to setup.

## Non-goals

- Including a speech or language model in the app.
- Using a cloud model to fill a gap, also one run by the phone's maker.
- The setup screen (decision 024) and how briefs are shown and shared (decision 023).

## Notes

- Only recent, high-end phones can do both. Many can transcribe, but few have a language model that can write a title and summary. The choice stays visible and explains this.

Design: [`026-on-device-transcription.design.md`](026-on-device-transcription.design.md)

## Verification

### core

- Tests (2026-12-20, pass): `d023_a_method_on_the_phone_gives_its_result_through_the_core`.
- Built: the core gives the audio and the context (`brief_start_on_device`) and takes the result or the reason (`brief_finish_on_device`). The speech and summary models are the app's.

### ios

- Tests (2026-12-20, pass): `BriefTests` (the two steps, no partial result, not ready, empty, an unreadable answer).
- Built: the phone's speech recogniser and language model (`AppleTranscriber`), written against the system's documentation and not run. Not run: the views are only syntax-checked here, and the snapshots and the real phone checks wait for step 4 on the Mac.

### android

- deferred

## History

- 2026-12-13: proposed
- 2026-12-13: accepted
- 2026-12-20: core built
- 2026-12-20: iOS written (built), not yet compiled on the Mac
