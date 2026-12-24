# Flim's own camera: outline

Status: outline, not a decision. Date: 2026-12-24. No design yet.

## Why this note exists

Board S25 shows a full-screen camera: tap for a photo, hold for a video, with flash, camera switch and gallery. Decision 016 describes it. For now Flim uses the system camera (the system picker): one photo or video at a time, in Apple's own screen. The user chose this on 2026-12-24. This note keeps what a later decision would need.

## What the system camera cannot do

- One control that takes a photo on tap and a video on hold.
- Flim's look, and Flim's own preview and send step straight after capture.
- Anything that needs the live camera feed, such as a hint or timer on the capture screen.

## What a decision for it would have to say

- **Intent:** the camera one tap from the chat, and tap or hold to choose photo or video. If it is written after 016's status is `built` or `done`, it amends 016 (`amends: [016]`).
- **Scope:** photo, video, flash, front and back camera, zoom, the limit on video length, what happens when a call or another app takes the camera or the microphone.
- **Permissions:** camera and microphone, asked when the camera is first opened and not before. What the screen shows when they are refused.
- **Privacy:** the same cleaning as for any photo (decision 016); no location is written.
- **Hand-over:** what goes into the preview before sending (caption, draw, quality, view once).
- **Android:** the same intent, a different toolkit. Decided there, not here.

## What it would need

- A phone to try it on. Orientation, focus, interruptions and audio while recording cannot be checked in the simulator or here.
- No new dependency: iOS AVFoundation is enough. A third-party camera library would only wrap it and would need a licence check (decision 030).

## When to write it

When the first testers say the system camera is in the way, or when the Mac step is done and there is time to try the camera on a phone.
