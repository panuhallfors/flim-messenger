---
decision: 004
slug: ios-ad-hoc-distribution
created: 2026-12-13
---

# 004 — iOS ad hoc distribution (design)

Companion to [`004-ios-ad-hoc-distribution.md`](004-ios-ad-hoc-distribution.md). **Replay-canonical** with that decision.

## Context

Apple's App Store terms are widely considered incompatible with the AGPL, and libsignal gives no exception. Ad hoc distribution needs no store agreement, and the group is small enough to support by hand.

## Product design

### Which iPhones

Flim needs **iOS 26** or later: iPhone 11 and later, and iPhone SE from 2020. This holds for every build of Flim for iPhone.

### Becoming a tester

1. The tester sends their iPhone's identifier to Panu. A page on `flim.me` explains how to find it; that page is not linked to from the actual [flim.me](http://flim.me) website, but Panu can share the link to people who need it.
2. The device is registered and added to the next build's profile.
3. The tester gets a private link. Opening it on the iPhone installs Flim.

### Each release

- Every build has a version number that matches a tag in the public repository. The install page links to that source.
- Builds are signed with an ad hoc profile for the app and all its extensions, and use Apple's production push service.
- Installing over an older version keeps all data, as long as the bundle identifier is the same (decision 005).
- The version file from decision 003 is updated once the build can be downloaded.

### Expiry

The app knows when its profile expires. From 30 days before, it shows the same note as for a newer version, saying the date. A fresh build is sent out before then.

### Device places

Places are counted per membership year. Keep at least 10 free for replacement phones.

## Platform notes

- Installing from a link uses Apple's `itms-services` manifest, served over HTTPS.
- **The install page and the build file are kept outside this repository and `website/`**, on a separate web address with a long random part. An ad hoc build contains the device identifiers of all testers, and the repository is public. The release script uploads both. The address is not written in the repository, and is changed if it leaks.

## Open issues

_(none)_

## History

- 2026-12-13: first write
- 2026-12-13: the install page and build files are kept outside the repository and the public site
- 2026-12-14: said which iPhones and iOS versions Flim needs
