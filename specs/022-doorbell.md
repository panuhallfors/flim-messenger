---
id: 022
slug: doorbell
title: Doorbell notifications and push relay
kind: product
status:
  core: built
  ios: built
  android: deferred
  server: built
created: 2026-12-13
amends: []
---

# 022 — Doorbell notifications and push relay

## Intent

When one Flim user writes to another, the notification arrives right away. The sender's app rings a "doorbell" through Flim's own push relay. The push carries no content, and the recipient's app fetches and decrypts the message itself.

## Acceptance

- [ ] When a Flim user writes to another Flim user, the recipient soon gets a notification with the real sender and text, also when Flim is not open.
- [ ] A muted chat gives no notification once Flim knows that it is muted, and the others cannot tell that it is muted.
- [ ] The relay, Apple and Google never receive message content, or who wrote to whom.
- [ ] The relay never has the user's Signal keys, phone number, account or contacts.
- [ ] The relay's stored data never shows who rang whom, or when.
- [ ] People using official Signal apps see nothing extra because of the doorbell.
- [ ] Before notifications are turned on, the user is told in plain words how they work and what the relay can see.

## Non-goals

- Timely notifications for messages sent from official Signal apps, including by people who also use Flim. Those follow decision 020.
- A setting to turn the relay off. Muting a chat removes it from the relay, and the phone's own settings turn off all notifications.
- Android phones without Google Play services. They use decision 020 only.
- Hiding from Apple or Google that a phone received a push.
- Hiding activity patterns from someone who controls the relay while it runs. The design limits what is stored.

## Notes

- Signal wakes its own apps with empty pushes, and its credentials work only for them. Flim copies the idea with its own credentials.
- Rejected: a relay linked to the user's account (it would hold keys and see all traffic), regular wake-up pushes to everyone (Apple slows them down), one token shared by all contacts (a single chat could not be muted), and changing tokens regularly (the push address gives the link away anyway).

Design: [`022-doorbell.design.md`](022-doorbell.design.md)

## Verification

### Prove early

Check these on real devices or services as soon as the code allows, before building further on them.

- The extension can stay connected to Signal for 20 seconds and receive a title that arrives in that time.
- A doorbell push starts the extension, which fetches and shows the real message within iOS's time and memory limits (decision 002).

### core

- Tests (2026-12-20, pass): `d022_registering_gives_the_relay_only_an_address_and_a_push_service`, `d022_a_chat_gets_its_own_token_only_after_registering_and_accepting`, `d022_someone_who_is_waiting_for_approval_is_given_no_token`, `d022_a_ring_sends_the_other_persons_token_and_nothing_else`, `d022_a_token_in_a_group_is_kept_for_each_member_and_rung_for_each`, `d022_muting_and_unmuting_keep_the_same_token_and_blocking_throws_it_away`, `d022_a_relay_that_forgot_us_is_registered_with_again_and_gets_the_tokens_back`, `d022_a_changed_push_address_is_sent_with_the_credential`, `d022_unlinking_takes_the_registration_away_from_the_relay`. They run against a stand-in relay that writes down what it is asked.
- Built: registering, tokens for each chat (made only for accepted chats), the token in the hidden field, ringing after Signal has accepted a new message, muting with a start time, removing on block, decline and unlinking, registering again when the relay has forgotten.
- Not seen: sending a message through Signal followed by a ring (the fake Signal server does not take sends); leaving a group removes its token (waits for decision 014's leaving); mutes that Signal sets (decision 032).
- After a review (2026-12-20, pass): `d022_a_first_token_for_a_chat_that_is_muted_already_starts_when_the_mute_ends`.

### ios

- 2026-12-19, iPhone, development build, push sent by `send-push.swift` with the app force-quit: the push starts the extension, and it stays connected for 20 to 23 seconds after the queue is empty (4 runs), without being stopped by iOS. A message from a friend's account was fetched and counted as new (2 runs). Messages sent from Desktop to Note to Self count as 0 new, by design (sent from another device).
- Tests (2026-12-20, pass): `DoorbellTests` (which push service the build uses, the push address as the relay wants it, telling the user once).
- Built (run B): registering the push address at each start, the extension showing what the core says is due, the explanation (S04b) and asking for permission only after it. Not run: the views are only syntax-checked here, and the snapshots and the real phone checks wait for step 4 on the Mac.
- Not yet: a second message arriving during the 20 seconds and getting a title, with the Release Testing build (production push service), and a large group.

### android

- deferred

### server

- Tests (2026-12-20, pass, `servers/relay`, against a PostgreSQL the test starts itself; Apple and Google are faked): `d022_a_ring_reaches_the_address_of_the_token_with_the_right_push_service`, `d022_the_sender_cannot_tell_a_known_token_from_an_unknown_removed_or_waiting_one`, `d022_a_token_with_a_start_time_rings_only_after_it`, `d022_a_token_can_ring_only_a_few_times_a_minute`, `d022_one_source_can_ring_only_so_much`, `d022_an_address_that_apple_or_google_refuse_is_erased_with_its_tokens`, `d022_a_failed_push_keeps_the_registration_and_is_not_tried_again`, `d022_a_new_push_address_and_unregistering_take_effect`, `d022_nobody_can_take_over_or_remove_the_token_of_another_registration`, `d022_requests_without_a_known_credential_or_with_bad_content_are_refused`, `d022_the_stored_data_has_no_record_of_who_rang_whom_or_when`.
- Built: registration, tokens as hashes with start times, ringing with the same answer for every token, limits in memory, erasing what Apple or Google refuse, totals for the whole service only, both of Apple's push services and Google's.
- Not seen: pushes through Apple and Google (the keys are the user's; the senders are written to Apple's and Google's documented interfaces and untested against them), the missing access log (decision 007's deployment).

## History

- 2026-12-13: proposed
- 2026-12-13: added waiting for the title of a voice message
- 2026-12-13: removed assumptions about force-quitting
- 2026-12-13: accepted
- 2026-12-14: ios implementing: the first slice, to check the assumptions above
- 2026-12-20: core and server built
- 2026-12-20: review fixes in the core
- 2026-12-20: iOS written (built), not yet compiled on the Mac
- 2026-12-20: amended by 035: while the app listens, the extension reads the database
