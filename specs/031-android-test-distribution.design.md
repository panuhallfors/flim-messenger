---
decision: 031
slug: android-test-distribution
created: 2026-12-13
---

# 031 — Android test distribution (design)

Companion to [`031-android-test-distribution.md`](031-android-test-distribution.md). **Replay-canonical** with that decision.

## Context

Google Play is not generally seen as conflicting with the AGPL, so this does not wait for the permissions in decision 030.

## Product design

### Stages on Google Play

| Stage | Who | Purpose |
|---|---|---|
| Internal test | Us and a few close testers | Quick checks of each build |
| Closed test | Invited testers, at least 15 | Real use, and Google's condition for a public release |
| Public release | Everyone | Decision 029 |

- Testers are invited by the email address of their Google account, and join with a link.
- Invite most testers straight to the closed test. Only that one counts towards Google's condition, and nobody can be in both.
- The closed test has more than the required 12 people, so that one person leaving does not delay the release.

### APK

- Each version in the closed test is also published as a signed APK in the repository's releases on GitHub, marked as a test version.
- It has the same version number and features as the Play version.
- The page `flim.me/apps/android` links to it, shows the fingerprint of the signing certificate, and explains how to install it.
- On phones without Google Play services there is no doorbell, so only decision 020's notifications work. The page says so.

### Signing

- We create the **app signing key** ourselves, and give Google Play a copy when setting up the app. The APK is signed with the same key, so either can replace the other.
- Letting Google create the key is not an option, because then we could not sign the APK ourselves. This is hard to change later.
- A separate **upload key** is used for sending builds to Google. It can be replaced if it is lost.
- The app signing key has two encrypted offline copies in different places. It is never in the repository or on a shared computer. Losing it means that people using the APK can no longer update.

### Identifier

`me.flim`, as for every build (decision 005).

### Updates

| Installed from | How it updates |
|---|---|
| Google Play | By itself |
| APK | Decision 003's version file shows the note, which opens the download page |

The version file's oldest working version applies to both.

### Developer verification

The developer's identity is verified in Play Console, and `me.flim` is registered there with the app signing key before the first APK is published. Otherwise ordinary installs of the APK could be blocked as Google's rule spreads.

### Each release

- The version matches a tag in the public repository. The release page and the testers' notes link to it.
- The same source is used for both. They are built with one script.
- Google's data safety form matches the privacy page (decision 028).

## Platform notes

- Android: an app bundle for Google Play and a universal APK, from one Gradle build.
- Push needs a Firebase project for Google's messaging service (decision 022). Firebase is used for nothing else, and its analytics are left out.

## Open issues

_(none)_

## History

- 2026-12-13: first write
