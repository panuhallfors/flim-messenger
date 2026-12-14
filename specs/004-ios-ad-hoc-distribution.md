---
id: 004
slug: ios-ad-hoc-distribution
title: iOS ad hoc distribution
kind: technical
status:
  ios: accepted
  site: accepted
created: 2026-12-13
amends: []
---

# 004 — iOS ad hoc distribution

## Intent

The first iPhone releases go to a small, known group as ad hoc builds. The route to TestFlight and the App Store is prepared in decision 030, and other ways are a later question (decision 029).

## Acceptance

- [ ] A tester whose iPhone has been registered can install Flim from a link, without a computer.
- [ ] Notifications work the same in that build as they would in a store build.
- [ ] A tester can install a newer version over the old one and keep their chats and link to Signal.
- [ ] Testers are told before their build stops working.
- [ ] Testers can get the source of the exact version they have.

## Non-goals

- The App Store and TestFlight (decision 030), alternative marketplaces and web distribution (decision 029).
- Open sign-up.
- Distributing Android builds (decision 031).

## Notes

- From general knowledge of Apple's rules, to be confirmed in the developer account: ad hoc needs a paid account, each device is registered by its identifier, there is room for 100 iPhones per membership year, and the provisioning profile lasts at most a year.

Design: [`004-ios-ad-hoc-distribution.design.md`](004-ios-ad-hoc-distribution.design.md)

## Verification

### Prove early

Check these on real devices or services as soon as the code allows, before building further on them.

- Push and the notification extension work in an ad hoc build on a registered iPhone.

### ios

- Tests: none yet

### site

- Tests: none yet

## History

- 2026-12-13: proposed
- 2026-12-13: accepted
- 2026-12-14: the design now says that Flim needs iOS 26 or later
