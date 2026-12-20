---
id: 020
slug: local-notifications
title: Background refresh and notifications
kind: product
status:
  core: implementing
  ios: built
  android: deferred
created: 2026-12-13
amends: []
---

# 020 — Background refresh and notifications

## Intent

Flim fetches messages whenever the phone lets it and shows normal notifications for them. This is the basis that works for every sender. Decision 022 makes it fast between Flim users.

## Acceptance

- [ ] Everything is there when the user opens Flim.
- [ ] Messages from any Signal user are notified when the phone lets Flim refresh in the background.
- [ ] A notification shows who wrote and what, unless the phone is set to hide previews, and opens the right chat.
- [ ] A voice message from Flim that is getting a title is notified once. The notification waits a moment for the title, and comes without it if it takes too long.
- [ ] A notification disappears when its message has been read on any of the user's devices.
- [ ] A muted chat does not notify.
- [ ] The same message never gives two notifications from Flim.

## Non-goals

- Promising when background refresh runs. The phone decides.
- Avoiding duplicates with the Signal app on the same phone. They are accepted, and the user can turn either one off.
- Replying from a notification.

Design: [`020-local-notifications.design.md`](020-local-notifications.design.md)

## Verification

### Prove early

Check these on real devices or services as soon as the code allows, before building further on them.

- How often the background refresh really runs: measure for a week on an iPhone where Flim is used daily, and on one where it is used rarely. If it is too rare to be useful, consider a new decision about an hourly silent push from the relay, which decision 022 leaves out.

### core

- Tests (2026-12-20, pass): `d020_a_new_message_notifies_once`, `d020_a_request_notifies_without_its_text`, `d020_a_muted_chat_and_the_chat_on_the_screen_do_not_notify`, `d020_a_message_older_than_a_day_when_first_fetched_does_not_alert_but_is_unread`, `d020_a_message_read_elsewhere_before_it_rang_does_not_ring_and_one_that_rang_is_withdrawn`, `d020_a_deleted_message_is_withdrawn`, `d020_a_reaction_to_the_users_own_message_notifies_if_turned_on_and_only_then`, `d020_a_missed_call_notifies_once_and_one_answered_elsewhere_does_not`.
- Built: the decision of what notifies, once, written with the message it is about; a request without its text; muted chats, old messages and the chat on the screen; withdrawing a notice when its message is read, deleted or expired; reactions (if on) and missed calls.
- Not built, so the component stays `implementing`: waiting up to 20 seconds for the title of a voice message marked "brief expected" (needs decisions 021 and 023), and a mention in a muted chat (needs the account's per-chat setting from decision 032). Background refresh scheduling, the badge and the banners are the apps'. How often refresh really runs is the prove-early measurement.
- After a review (2026-12-20, pass): `d020_a_message_that_comes_after_an_expired_one_still_notifies`; the notice of a missed call goes when the call is seen.

### ios

- Tests (2026-12-20, pass): `RefreshTests` (a run, a failed run, the open chat, withdrawing, hidden previews, the badge).
- Built: staying connected while open, a refresh requested 15 minutes ahead, notifications from what the core says is due, the badge and tapping to open the chat. The 20-second wait for a title is the core's part. Not measured: how often the phone really runs it. Not run: the views are only syntax-checked here, and the snapshots and the real phone checks wait for step 4 on the Mac.

### android

- deferred

## History

- 2026-12-13: proposed
- 2026-12-13: the notification of a voice message from Flim waits briefly for its title
- 2026-12-13: added measuring the background refresh
- 2026-12-13: accepted
- 2026-12-20: core started: what notifies
- 2026-12-20: review fixes in the core
- 2026-12-20: iOS written (built), not yet compiled on the Mac
- 2026-12-20: amended by 035: while open, one connection that stays open instead of repeated fetches
