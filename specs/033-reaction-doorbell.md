---
id: 033
slug: reaction-doorbell
title: Doorbell for reactions
kind: product
status:
  core: deferred
  ios: deferred
  android: deferred
created: 2026-12-13
amends: [020, 022]
---

# 033 — Doorbell for reactions

## Intent

When a Flim user reacts to the user's message, the notification arrives right away, and iPhones no longer show empty notifications. This waits for a special permission from Apple.

## Acceptance

- [ ] A reaction from a Flim user to the user's own message is notified right away, if reaction notifications are on.
- [ ] If they are off, or the chat is muted, nothing is shown.
- [ ] A doorbell that has nothing to show no longer shows "New message" on iPhone.

## Non-goals

- Ringing for anything else, such as edits or group changes.

## Notes

- iOS shows something for every visible push, unless Apple has given the app permission to leave it out (the entitlement `com.apple.developer.usernotifications.filtering`). Apple decides case by case. From general knowledge, to be confirmed when applying.
- The sender cannot know whether the recipient has reactions turned off, or which phone or version they have. Ringing for reactions therefore starts only when every version of Flim in use can show nothing: two months after the first release with the permission (decision 003).

Design: none yet. It is written when Apple has given the permission.

## Verification

### core

- deferred

### ios

- deferred

### android

- deferred

## History

- 2026-12-13: proposed, deferred until Apple gives the permission
