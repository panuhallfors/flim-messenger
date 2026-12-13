---
id: 031
slug: android-test-distribution
title: Android test distribution
kind: technical
status:
  android: deferred
  site: deferred
created: 2026-12-13
amends: []
---

# 031 — Android test distribution

## Intent

The first Android versions reach testers through Google Play's test tracks, and as a signed APK for people who do not use Google Play. Both are the same app as the later public version (decision 029).

## Acceptance

- [ ] An invited tester can install Flim from Google Play with a link, and gets updates automatically.
- [ ] Someone without Google Play can download and install the same version as an APK.
- [ ] A tester can move between the Play version, the APK and the later public version, and keep their chats and link to Signal.
- [ ] Someone using the APK is told when there is a newer version, and where to get it.
- [ ] Testers can get the source of the exact version they have.
- [ ] The testing has met Google's conditions for a public release by the time decision 029 needs it.

## Non-goals

- The public release on Google Play (decision 029).
- Firebase App Distribution or another separate testing service. Google Play is needed anyway.
- Other app stores, such as F-Droid.
- Updating the APK from inside the app.

## Notes

Read from Google's help and developer pages on 2026-12-13:

- An [internal test](https://support.google.com/googleplay/android-developer/answer/9845334) can have up to 100 testers, by email address. New versions reach them within minutes.
- A personal developer account created after 13 November 2023 must run a [closed test](https://support.google.com/googleplay/android-developer/answer/14151465) before a public release: at least 12 testers, opted in for 14 days in a row.
- Someone in the internal test cannot join the closed test without leaving the internal one first.
- The developer can [provide their own app signing key](https://support.google.com/googleplay/android-developer/answer/9842756) to Google Play, and use the same key elsewhere.
- [Developer verification](https://developer.android.com/developer-verification) also covers apps installed outside Google Play. It began in selected regions on 30 September 2026 and expands globally in 2027. A Play Console account can be used to register such apps.

Design: [`031-android-test-distribution.design.md`](031-android-test-distribution.design.md)

## Verification

### Prove early

Check these on real devices or services as soon as the code allows, before building further on them.

- The Play version and the APK install over each other in both directions, with chats and the link to Signal intact.

### android

- deferred

### site

- deferred

## History

- 2026-12-13: proposed, deferred with the rest of Android
