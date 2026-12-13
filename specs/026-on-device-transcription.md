---
id: 026
slug: on-device-transcription
title: Transcription on the phone
kind: technical
status:
  core: accepted
  ios: accepted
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

- Tests: none yet

### ios

- Tests: none yet

### android

- deferred

## History

- 2026-12-13: proposed
- 2026-12-13: accepted
