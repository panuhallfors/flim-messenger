---
id: 020
slug: local-notifications
title: Background refresh and notifications
kind: product
status:
  core: accepted
  ios: accepted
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

- Tests: none yet

### ios

- Tests: none yet

### android

- deferred

## History

- 2026-12-13: proposed
- 2026-12-13: the notification of a voice message from Flim waits briefly for its title
- 2026-12-13: added measuring the background refresh
- 2026-12-13: accepted
