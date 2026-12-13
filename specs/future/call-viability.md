# Calls in Flim: viability notes

Status: exploration, not a decision. Date: 2026-12-13.
Based on knowledge of Signal's calling architecture and decisions 007 (server deployment) and 022 (doorbell). What Flim does with calls today is decision 018. Not checked against current RingRTC or libsignal APIs; verify before committing.

## Summary

Voice and video calls are feasible but hard. Signal's media stack is open source, so the media layer isn't the problem. The hard parts are OS call integration and incoming-call wake-up, which Flim's current push design doesn't cover.

Rough scale for a small team: 1:1 calls take months, group calls roughly twice that.

## Building blocks

1. **RingRTC**: Signal's calling library (Rust, WebRTC fork). Handles 1:1 and group calls and the call state machine. Bindings for iOS, Android and Desktop.
2. **Call signaling over Signal messages**: offer, answer, ICE candidates, hangup and busy are encrypted call messages sent between devices. Flim's existing linked-device login and websocket fetch is the transport.
3. **TURN relays**: credentials fetched from Signal's server with the account's auth. A linked device can do this (Desktop does).
4. **Group calls**: Signal's SFU plus group-call credentials and end-to-end frame encryption. A large piece of work on its own.
5. **Native call UI**:
   - iOS: CallKit, PushKit VoIP pushes, audio session handling, Picture-in-Picture.
   - Android: full-screen-intent incoming-call notification (restricted on Android 14+), foreground service with microphone and camera types, audio focus, Bluetooth routing.
6. **Media UX**: capture, device switching, mute and speaker controls, network quality, call history, missed-call entries.

## Where the current architecture conflicts

- **No ringing from Signal.** Signal wakes only its official apps. Flim's doorbell is sender-triggered, so a call from someone not using Flim never wakes it, and background refresh is far too slow for a call that rings about a minute.
- **iOS needs VoIP pushes.** The relay sends ordinary pushes today. VoIP pushes use a different token and topic, and every one must lead to a real CallKit call or Apple terminates the app. The relay would need a second push type and a design that fits its no-history and generic-payload rules.
- **Duplicate ringing** if official Signal runs on the same phone.
- **Relay deployment** would change: a second APNs credential, and "a call is ringing now" is a more sensitive event for the relay to see.
- **Dependence on Signal's infrastructure** (TURN, SFU) for a third-party linked device.
- **Licensing**: RingRTC and libsignal are AGPL-3.0. Check what Flim's obligations are.

## Suggested order

1. Outgoing 1:1 audio (no wake-up design needed).
2. 1:1 video.
3. Incoming 1:1 ringing, after deciding how the relay handles VoIP pushes.
4. Group calls.

## If Flim has no calls feature

Flim is a linked device, so call messages still arrive in its queue:

- **Offers and follow-ups** (offer, hangup, busy) are delivered to every linked device. Flim learns who called and when.
- **"Answered elsewhere"** is signaled by a hangup naming the device that handled the call.
- **Group call announcements** arrive as group-call update messages in the chat.
- **Call history sync** from the primary device may arrive as synced call events. Verify in the current protobuf definitions.

What Flim must still do:

- Accept and acknowledge these messages without errors.
- Choose between ignoring them and showing chat events such as "Missed call".
- Never post a "calling you" notification for a stale offer. Offers older than the ring window become missed-call entries or are dropped.

There is no ringing and no media without a calls feature.

## Open questions

- How should the relay send call doorbells (VoIP push, payload, privacy impact)?
- Should Flim ring at all when official Signal is on the same phone?
- Does Signal's server keep accepting a third-party linked device for TURN and SFU access?
- What are the AGPL obligations for RingRTC in Flim?
- Does the call-event sync reach linked devices, and is it worth storing?
