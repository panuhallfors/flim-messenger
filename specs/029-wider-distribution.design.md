---
decision: 029
slug: wider-distribution
created: 2026-12-13
---

# 029 — Wider distribution (design)

Companion to [`029-wider-distribution.md`](029-wider-distribution.md). **Replay-canonical** with that decision.

## Context

Apple's App Store terms are widely considered incompatible with the AGPL. Signal can publish its own app there because it owns the copyright. libsignal has no exception for others, and the one in libsignal-service-rs may not cover all of it (decision 030).

## Product design

### Routes for iPhone

| Route | State, December 2026 |
|---|---|
| Existing EU marketplace, such as AltStore PAL | Looks the most realistic. EU users only. Apple still checks and signs the app. |
| Installing from Flim's own site (EU) | Apple asks for one of several proofs, such as a good D&B score, listed venture funding, a letter of credit for USD 1,000,000, or over a million yearly installs. Not realistic now. |
| App Store | Reaches everyone. Needs licence permissions first. Prepared in decision 030. |

Apple changed these rules on 1 October 2026. Check them again before choosing.

### Android

Google Play, with the same version numbers and release rhythm as iOS. Testing before that, the signing key and the APK are in decision 031. The data safety form names the push address, the relay and the transcription choices.

### Listing

- Name: **Flim Messenger**, in every store and language, and in TestFlight. The installed app is still called **Flim** on the phone, and the listing's own text says Flim after the first mention (decision 005).
- Short and full description, screenshots from the real app with made-up people, category, age rating and privacy details, in English and Finnish.
- Icon and other artwork from decision 005's masters. Signal's name is used only in plain descriptions (decision 001).

## Open issues

- Which route to use for iPhone.
- Whether push and the notification extension work in an app installed through a marketplace.

## History

- 2026-12-13: first write
- 2026-12-13: store listings are named "Flim Messenger"; "Flim" stays the name elsewhere
