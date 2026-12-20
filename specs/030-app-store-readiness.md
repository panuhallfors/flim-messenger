---
id: 030
slug: app-store-readiness
title: Ready for TestFlight and the App Store
kind: technical
status:
  ios: built
  site: built
created: 2026-12-13
amends: []
---

# 030 — Ready for TestFlight and the App Store

## Intent

Flim can go to TestFlight and the App Store soon after the AGPL question is solved. The release route is built and kept working alongside ad hoc builds (decision 004).

## Acceptance

- [ ] The same source and version can be built for ad hoc distribution and for App Store Connect, and the two builds behave the same.
- [ ] The App Store build is made and checked locally for every release, so the route does not break unnoticed.
- [ ] Nothing can be uploaded to Apple until the permissions have been recorded in the repository and the lock has been opened on purpose.
- [ ] It is written down whose permission is needed, who has given it, and for what.
- [ ] Once the permissions are in place, the first TestFlight build needs no changes to the app, only the listing and Apple's review.
- [ ] A tester can move from the ad hoc build to TestFlight and later the App Store, and keep their chats and link to Signal.

## Non-goals

- Uploading anything to Apple before the permissions exist, including builds only for ourselves.
- Replacing ad hoc distribution. It stays until this route is open.
- EU marketplaces and Google Play (decision 029).
- Changing features to suit Apple's review. If Apple requires that, it is a new decision.

## Notes

Read on 2026-12-13:

- libsignal is licensed under the AGPLv3 with no App Store exception. Signal requires a contributor agreement for it, so Signal can probably grant an exception alone.
- libsignal-service-rs has an additional permission for the App Store. It was granted by Open Whisper Systems and refers to the GPLv3, while the library is AGPL-3.0. It may not cover code written by Whisperfish's contributors.

Design: [`030-app-store-readiness.design.md`](030-app-store-readiness.design.md)

## Verification

### Prove early

Check these on real devices or services as soon as the code allows, before building further on them.

- Installing a build with another signature but the same identifier over an ad hoc build keeps the database, keys and link to Signal. This can be tried between development and ad hoc builds before anything goes to Apple.

### ios

- Prove early, 2026-12-19, iPhone: a Release Testing (Ad Hoc) build, exported with a different signature but the same identifier, was installed over the development build. It kept the database, keys and link to Signal: it was still linked and showed its messages, and the push worked with it. Nothing was uploaded to Apple.
- Built (2026-12-20): `ios/scripts/release.sh appstore` builds, signs and checks the App Store version for a tagged, clean tree, then stops; it reports the lock from `licensing/check.sh` and never uploads. Nothing was uploaded to Apple. Not run: the views are only syntax-checked here, and the snapshots and the real phone checks wait for step 4 on the Mac.

### site

- Tests (2026-12-20, pass): `licensing/test.sh`: the lock is closed now, stays closed with some permissions missing or without who gave one, and opens only when all are given.
- Built: `licensing/` with the list of permissions (none given), the lock check for the release script, drafts of the requests to Signal and Whisperfish, and a draft of the section 7 permission for Flim's own code. None of the drafts has been sent or published.
- Not done: the release script and the two export methods (iOS), the listing texts, and the links on `/apps/ios` (there are none yet).

## History

- 2026-12-13: proposed
- 2026-12-13: accepted
- 2026-12-16: the request to Signal names all Signal repositories in Flim, not only libsignal (`SparsePostQuantumRatchet`, `partial-default`). Code under MPL-2.0 (UniFFI, `hpke-rs`) needs no permission: only its source and notices (project owner's reading, 2026-12-16).
- 2026-12-20: site built: `licensing/` and its lock
- 2026-12-20: iOS written (built), not yet compiled on the Mac
