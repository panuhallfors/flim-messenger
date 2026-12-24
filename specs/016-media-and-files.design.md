---
decision: 016
slug: media-and-files
created: 2026-12-13
---

# 016 — Media, files and other attachments (design)

Companion to [`016-media-and-files.md`](016-media-and-files.md). **Replay-canonical** with that decision.

## Context

Boards: S24–S26, S28, S30–S33.

## Product design

### Attach (S24)

"+" opens a tray above the strip: the camera and recent photos, then **Gallery, File, Contact, Location, Poll**.

The board also shows GIF. It is left out, because GIF search would send the user's searches to another company. GIFs from the gallery work.

### Camera and preview (S25, S26)

- Full screen: tap for a photo, hold for a video, with flash, camera switch and gallery.
- Before sending: caption, draw, add more, standard or high quality, and **view once** for a single photo or video.
- A voice caption can be recorded. It is sent as a voice message right after the photo.
- Location and other hidden details are removed from photos and videos before sending.

### In the chat (S28)

- One photo keeps its shape (but we limit how much it can take vertical space). Several form a grid. Videos show a still, a play button and their length.
- Files show type, name and size. Tapping opens the system's viewer.
- Photos and files download by themselves on Wi-Fi. On a mobile network, photos do, and large items wait for a tap.
- Sending and downloading show progress and can be cancelled and retried.

### Viewer (S30–S32)

- Sender, date and place in the set, with caption, thumbnails, Share, Forward, Save and Reply.
- A tap hides or shows the controls, and dragging down closes.
- A video opens with its controls visible and starts playing. Clicking on the video surface hides them, and a tap brings them back.
- The "⋯" button drawn on S30 is not part of the design and is not built: its actions (Share, Forward, Save, Reply) already have their own buttons, so it would have nothing to hold.

### View once

Opened once, then gone, on all the user's devices. It cannot be saved, shared or forwarded, and is left out of the shared media view.

### Contact, location, poll

- **Contact:** the user picks which details to share. A received one can start a chat.
- **Location:** one place, chosen on a map, sent as a Google Maps link with a small picture of the map. The link works on every phone and computer. The phone's own map service draws the map and the picture: Apple's on iOS, Google's on Android. It can therefore see which area is shown. Receiving a location contacts nobody until the link is opened. Flim asks for location permission only here.
- **Poll:** a question and choices, with one or several answers. Votes update live, and the author can close it.

### Everything shared (S33)

From contact or group info: Media, Files, Links, grouped by time. Voice messages are found through search (decision 010).

## Platform notes

- iOS: the system photo picker, which needs no access to the whole library. Recent photos in the tray need permission, and the tray works without it.
- Android: the system photo picker.
- The map comes from the platform: MapKit on iOS, Google Maps on Android.

## Open issues

_(none)_

## History

- 2026-12-13: first write
- 2026-12-13: said what a shared location contains and who draws the map
- 2026-12-13: Google Maps on Android
- 2026-12-24: remark that the "⋯" button of S30 is not built, as it has nothing to hold
