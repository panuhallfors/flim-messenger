---
decision: 026
slug: on-device-transcription
created: 2026-12-13
---

# 026 — Transcription on the phone (design)

Companion to [`026-on-device-transcription.md`](026-on-device-transcription.md). **Replay-canonical** with that decision.

## Context

Implements decision 023's contract. The app provides the models to the core, because they belong to the operating system (decision 002).

## Product design

### When the phone can do it

All of these, as reported by the system at that moment:

1. Speech to text on the device, for at least one language.
2. A language model on the device that accepts the prompts of decision 025. One that only makes fixed bullet points is not enough.
3. Both downloaded and ready.

Otherwise the choice is disabled, with one of these reasons: no speech recognition on this phone, no suitable language model, the models are still being prepared, or the phone's language is not supported. Flim may start the system's own download. It never switches to another method by itself.

### Making a brief

1. The system's speech recognition makes the transcript, with the best engine the phone has for the language.
2. The language model gets the same two messages as in decision 025 and gives a title and summary. Where the system can guarantee the two fields, that is used.

If either step fails, there is no result. There is no partial result.

If a system function can also use a cloud model, only its on-device mode is used. If that is not available, the phone counts as not able.

### Failures

| What happens | Failure (decision 023) |
|---|---|
| The phone is not ready right now | General, with "On this device isn't ready yet." |
| Language not supported, or a model fails | General, with a short reason if there is a useful one |
| Empty transcript, or no title and summary fields | Unusable answer |

"Not set up" is used only when no method is chosen.

Cancelling stops both steps.

## Platform notes

The system's own answer decides. These lists are background, from October 2026.

- iOS: the system speech analyser (iOS 26 and later) and the on-device Apple foundation model, with Apple Intelligence turned on. That means iPhone 15 Pro, iPhone 16 and later.
- Android: the on-device speech recogniser, and Gemini Nano through the system's prompt interface, on recent high-end phones.

## Open issues

_(none)_

## History

- 2026-12-13: first write
