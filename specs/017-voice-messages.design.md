---
decision: 017
slug: voice-messages
created: 2026-12-13
---

# 017 — Recording and playing voice messages (design)

Companion to [`017-voice-messages.md`](017-voice-messages.md). **Replay-canonical** with that decision.

## Context

Boards: S21, S22, S34. Player looks are decision 006.

## Product design

### Recording

Recording starts as soon as the button is pressed. What happens next depends on when it is released:

| | Tap: released within 1 second (S22) | Hold: longer than 1 second (S21) |
|---|---|---|
| While recording | Red dot, time, growing waveform, "Tap to stop and send" | The button becomes a large circle under the finger |
| Send | Tap the stop button | Let go |
| Cancel | Delete button | Slide left |

- There is no lock gesture: a tap already records hands-free.
- The strip stays in place. Leaving the chat while recording pauses it and keeps it as a draft.
- The first use asks for microphone permission. That press does not record.
- With text in the field, the record button is replaced by Send.

### Interruptions

- A phone call, another app taking the microphone or the app being closed **pauses** the recording and keeps it as a draft. It is never sent by itself.
- Returning to the chat shows the paused recording, with delete and send.
- The phone may lock during a hands-free recording without stopping it.

### Sending

It is sent at once, marked as a voice message. Nothing waits for a summary (decision 023).

### Playing

- Play, pause and drag along the waveform. The time counts up and the waveform fills.
- **Speed:** while a message plays, a small button in the player switches between 1×, 1.5× and 2×. The pitch of the voice stays the same. The choice is remembered on this phone for all voice messages.
- One voice message plays at a time. When one ends, the next unplayed one in the same chat starts if it follows directly.
- Playing continues when the user leaves the chat or locks the phone, with the system's own controls.
- Holding the phone to the ear plays through the earpiece.
- An unplayed voice message has a small dot. Listening is synced to the user's other devices, and tells the sender if read receipts are on.

### Accessibility

Recording works with taps alone. Start, stop and cancel are announced and have a light haptic.

## Platform notes

- Format: AAC in an MP4 container, mono, the same as the official apps use.
- iOS: background audio is declared for playing and recording.
- Android: a foreground service of the microphone type while recording.

## Open issues

_(none)_

## History

- 2026-12-13: first write
- 2026-12-13: added playback speed
