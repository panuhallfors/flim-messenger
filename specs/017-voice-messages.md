---
id: 017
slug: voice-messages
title: Recording and playing voice messages
kind: product
status:
  core: built
  ios: built
  android: deferred
created: 2026-12-13
amends: []
---

# 017 — Recording and playing voice messages

## Intent

Sending a voice message is the quickest thing to do in Flim, and listening to one is simple.

## Acceptance

- [ ] The record button is the main button in every chat. One tap starts a hands-free recording, and the next tap sends it.
- [ ] Holding the button records for as long as it is held, and letting go sends.
- [ ] A recording can always be cancelled before it is sent.
- [ ] A recording is never lost or sent by accident because of a phone call or because the app was closed.
- [ ] The user can listen faster than normal speed.
- [ ] Voice messages play in the official apps as voice messages, and theirs play in Flim.

## Non-goals

- Title, summary and transcript (decisions 023–027).
- Listening to a recording before sending it.
- Editing recordings.

Design: [`017-voice-messages.design.md`](017-voice-messages.design.md)

## Verification

### core

- Tests (2026-12-20, pass): `d017_a_voice_message_is_played_once_and_the_other_devices_know`, `d017_a_voice_message_from_another_app_is_a_voice_message`, `d016_view_once_is_for_one_photo_or_video_and_a_voice_message_for_one_recording`.
- Built: a voice message is one audio file with the voice flag, in both directions; played state, also from the user's other devices; kept out of the shared-media view.
- Waiting for the app: recording, hold to talk, cancelling and recovering after a call, the waveform and playback speed. Waiting for live Signal: playing in the official apps.

### ios

- Tests (2026-12-20, pass): `VoiceTests` (tap, hold, slide to cancel, interruptions, the kept draft, speeds, the next voice message, the waveform).
- Built: recording, the player, the speed button, playing on with the screen locked and the earpiece next to the ear. Not run: the views are only syntax-checked here, and the snapshots and the real phone checks wait for step 4 on the Mac.

### android

- deferred

## History

- 2026-12-13: proposed
- 2026-12-13: added playback speed
- 2026-12-13: accepted
- 2026-12-20: core built
- 2026-12-20: iOS written (built), not yet compiled on the Mac
