---
id: 016
slug: media-and-files
title: Media, files and other attachments
kind: product
status:
  core: built
  ios: implementing
  android: deferred
created: 2026-12-13
amends: []
---

# 016 — Media, files and other attachments

## Intent

Photos, videos and files are easy to send and pleasant to look at, and the camera is one tap away in every chat.

## Acceptance

- [ ] The user can take a photo or video and send it from the camera button next to the record button.
- [ ] Photos, videos and files sent from Flim open in the official apps, and the other way round.
- [ ] Several photos sent together appear as one grid and can be browsed full screen.
- [ ] Videos open full screen, with controls that hide while playing.
- [ ] The user can find everything shared in a chat in one place.
- [ ] Photos sent from Flim do not reveal where they were taken.

## Non-goals

- Sending stickers.
- Editing videos.
- Sharing the user's location continuously.

Design: [`016-media-and-files.design.md`](016-media-and-files.design.md)

## Verification

### core

- Tests (2026-12-20, pass): `d016_files_that_arrive_are_listed_and_wait_to_be_fetched`, `d016_what_is_fetched_by_itself_depends_on_the_network`, `d016_nothing_is_fetched_for_a_request_that_was_not_accepted`, `d016_a_photo_is_made_clean_before_it_is_kept_for_sending`, `d016_a_photo_loses_where_it_was_taken_and_keeps_which_way_up_it_is`, `d016_text_and_time_in_other_picture_formats_go_too`, `d016_what_cannot_be_made_clean_is_refused_and_nothing_is_kept`, `d016_everything_shared_in_a_chat_is_found_by_kind_without_view_once_and_voice`, `d016_the_files_of_a_message_that_is_gone_are_removed_from_the_phone`, `d016_view_once_is_for_one_photo_or_video_and_a_voice_message_for_one_recording`, and the view-once tests in `tests/media.rs`.
- Built: attachments as a list on a message, fetching (not before a request is accepted), writing several files, metadata stripped for JPEG, PNG and WebP, view-once, the shared-media view, files removed with their message.
- Built later the same day: polls (create, vote, change or take back a vote, close; older votes, closed polls and invalid choices are ignored), contact cards (sent and received), a place sent as a link to a map (`https://www.google.com/maps?q=…`), and forwarding a message with its files to other chats. Tests in `tests/shared.rs` and the forward test in `tests/media.rs`.
- Waiting for the app: camera and picking, thumbnails and the grid, cleaning of HEIC and video (the core refuses what it cannot clean), full-screen viewing. Waiting for live Signal: real uploads and downloads in both directions with the official apps. Files over 64 MB need streaming and are refused.
- After a review (2026-12-20, pass): `d016_details_after_the_start_of_the_picture_go_too`.

### ios

- Tests (2026-12-20, pass): `MediaTests` (the layout of one and several, sizes and lengths, quality, preparing, view once, the shared media by month).
- Built: the tray with gallery, camera and files, the preview before sending, the grid, files, the viewer with swipe and the controls, and view once.
- Built later the same day: the tray rows for contact, location and poll, the poll with a bar for each choice and one tap to vote, the contact card with a way to save it, sending the place as a link, and forwarding from the message menu (`PollTests`, `CardTests`, `SharingSendTests`, `ForwardTests`).
- Not built: drawing, a voice caption, the screen of everything shared (S33, its model is done) and the viewer's Save, Share and Forward. The system camera is used for now, by the user's choice (2026-12-24); Flim's own camera with tap and hold is outlined in `specs/future/own-camera.md`. Not run: the views are only syntax-checked here, and the snapshots and the real phone checks wait for step 4 on the Mac.

### android

- deferred

## History

- 2026-12-13: proposed
- 2026-12-13: accepted
- 2026-12-20: core started: attachments, media cleaning, view-once, shared media
- 2026-12-20: review fixes in the core
- 2026-12-20: iOS written (part is built), not yet compiled on the Mac
- 2026-12-20: core built: polls, contact cards, places as links and forwarding
- 2026-12-20: iOS: tray rows, poll, contact card, place and forwarding written; the rest of the decision stays to do
- 2026-12-24: votes that arrive before their poll wait for it, as edits and deletes do
- 2026-12-24: the system camera is used for now; an outline for Flim's own camera is in specs/future
