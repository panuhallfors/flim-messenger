---
id: 023
slug: voice-brief
title: Voice message title, summary and transcript
kind: product
status:
  core: accepted
  ios: accepted
  android: deferred
created: 2026-12-13
amends: []
---

# 023 — Voice message title, summary and transcript

## Intent

A voice message in Flim shows a one-line title and a short summary, and the full transcript on request. The sender's own app makes them and shares them: invisibly to other Flim users, and, if the user wants, as a short reply to people using official Signal apps.

## Acceptance

- [ ] Once ready, a title and summary show under the voice message. The full transcript is one tap away on the same message, and the text can be selected and copied.
- [ ] The voice message is sent at once and can be played whether or not there is a summary.
- [ ] When the sender uses Flim, the recipient's Flim shows the sender's version. When the sender does not, Flim makes one on the recipient's side.
- [ ] People without Flim get the title and summary as one reply to the voice message, when the setting is on. It says that Flim made it.
- [ ] No visible summary is sent to non-Flim users by itself before the user has said yes. Flim asks until the user has chosen, and the choice can be changed in Settings.
- [ ] With the setting off, the user can still share the summary of a single voice message.
- [ ] A summary made by a recipient stays on their own phone.
- [ ] When Flim is opened, new voice messages that have arrived since the last time get a summary, if they are at most a month old. Others get one when the user asks for it in the message menu.
- [ ] When it fails, the reason is shown in plain words in the same place, with a next step. Other people do not see the failure.
- [ ] Deleting a voice message for everyone, or its timer running out, also removes its title, summary and transcript.

## Non-goals

- How speech becomes text (decisions 025–027), and choosing the method (decision 024).
- Sharing the full transcript visibly with people without Flim.
- Editing the title, summary or transcript.
- Replacing a result that is already shown.
- Transcribing audio or video files that are not voice messages.
- A promise that the work finishes after the phone has stopped the app.

## Notes

Read from Signal's public source on 2026-12-13: the iOS, Android and Desktop apps all refuse edits to voice messages, so a summary cannot be added to a voice message after it is sent. People without Flim need a separate message.

Design: [`023-voice-brief.design.md`](023-voice-brief.design.md)

## Verification

### Prove early

Check these on real devices or services as soon as the code allows, before building further on them.

- How the shared reply looks and notifies in the official apps on iOS, Android and Desktop.

### core

- Tests: none yet

### ios

- Tests: none yet

### android

- deferred

## History

- 2026-12-13: proposed
- 2026-12-13: no visible summary is sent before the user has chosen
- 2026-12-13: new voice messages get summaries when Flim opens, others on request
- 2026-12-13: accepted
