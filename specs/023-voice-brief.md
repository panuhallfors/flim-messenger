---
id: 023
slug: voice-brief
title: Voice message title, summary and transcript
kind: product
status:
  core: built
  ios: built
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

- Tests (2026-12-20, pass): `d023_a_brief_from_the_sender_is_attached_to_their_voice_message_also_if_it_comes_first`, `d023_the_texts_are_cut_at_the_limits_and_the_first_result_is_kept`, `d023_a_brief_about_a_voice_message_of_someone_else_is_ignored`, `d023_a_visible_reply_to_their_own_voice_message_is_folded_in_and_another_stays_a_message`, `d023_a_marked_voice_message_waits_for_the_senders_version_for_a_minute_and_none_coming_ends_it`, `d023_a_marked_voice_message_whose_version_never_comes_is_made_here_after_the_minute`, `d023_only_new_voice_messages_get_a_brief_by_themselves_and_older_ones_are_left_alone`, `d023_a_voice_message_over_a_month_old_or_in_a_request_gets_nothing_by_itself`, `d023_the_context_is_the_reply_target_and_five_messages_before_as_text`, `d023_the_visible_reply_is_cut_and_says_who_made_it_and_is_left_out_when_empty`, `d023_a_brief_is_made_with_the_method_and_stays_on_the_phone_if_the_minute_has_passed`, `d023_a_failure_is_shown_with_its_reason_and_a_later_try_can_make_it`, `d023_a_method_on_the_phone_gives_its_result_through_the_core`, `d023_the_question_comes_with_a_ready_summary_only_while_the_setting_is_ask_and_someone_lacks_flim`, `d023_deleting_a_voice_message_for_everyone_or_its_expiry_removes_its_brief`, `d021_a_long_transcript_is_shortened_from_the_end_to_fit_the_field`, `d020_a_notification_for_a_voice_message_waits_for_its_title_for_20_seconds`, `d020_a_voice_message_whose_title_does_not_come_is_notified_as_an_ordinary_one_after_20_seconds`.
- Built: the `briefs` table, the hidden-field parts (marked voice message, "no brief", the brief itself), belief only from the sender of the voice message, folding of the visible reply, the one-minute rules counted from Signal's server time, the context, the question and its answer, sharing, and removal with the voice message.
- Not built: deleting a voice message for everyone does not yet delete the visible reply or the hidden message that the user sent for it (the received side drops the brief, as tested). Settings for the length of the wait and the app's own screens are the app's.
- Not run live: sending the hidden message and the visible reply (the fake server does not take sends), and how the reply looks in the official apps (prove early, above). The app calls `brief_candidates` when Flim opens and `make_brief` or `brief_start_on_device` one at a time.
- After a review (2026-12-20, pass): `d023_what_came_before_a_method_was_set_up_is_left_alone_also_if_it_was_marked`, `d023_a_result_for_a_voice_message_deleted_meanwhile_is_thrown_away`, `d023_a_recording_that_is_gone_is_a_failure_and_not_work_that_never_ends`, `d023_a_voice_message_from_the_users_other_flim_is_treated_as_received`. The app gives the first line of the visible reply in its language (`brief_heading`). Sharing again within the minute and deleting the visible reply with its voice message are built but not tested: the fake Signal server takes no sends.

### ios

- Tests (2026-12-20, pass): `BriefTests` (the worker and its stops, the line's states, failures, the question).
- Built: the line under a voice message, the transcript on a tap, the question, "Make a summary" and "Share summary". Not run: the views are only syntax-checked here, and the snapshots and the real phone checks wait for step 4 on the Mac.

### android

- deferred

## History

- 2026-12-13: proposed
- 2026-12-13: no visible summary is sent before the user has chosen
- 2026-12-13: new voice messages get summaries when Flim opens, others on request
- 2026-12-13: accepted
- 2026-12-20: core built
- 2026-12-20: review fixes in the core
- 2026-12-20: iOS written (built), not yet compiled on the Mac
