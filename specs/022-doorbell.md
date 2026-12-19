---
id: 022
slug: doorbell
title: Doorbell notifications and push relay
kind: product
status:
  core: accepted
  ios: implementing
  android: deferred
  server: accepted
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

- Tests: none yet

### ios

- 2026-12-19, iPhone, development build, push sent by `send-push.swift` with the app force-quit: the push starts the extension, and it stays connected for 20 to 23 seconds after the queue is empty (4 runs), without being stopped by iOS. A message from a friend's account was fetched and counted as new (2 runs). Messages sent from Desktop to Note to Self count as 0 new, by design (sent from another device).
- Not yet: a second message arriving during the 20 seconds and getting a title, with the Release Testing build (production push service), and a large group.

### android

- deferred

### server

- Tests: none yet

## History

- 2026-12-13: proposed
- 2026-12-13: added waiting for the title of a voice message
- 2026-12-13: removed assumptions about force-quitting
- 2026-12-13: accepted
- 2026-12-14: ios implementing: the first slice, to check the assumptions above
