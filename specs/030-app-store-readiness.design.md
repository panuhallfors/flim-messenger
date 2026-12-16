---
decision: 030
slug: app-store-readiness
created: 2026-12-13
---

# 030 — Ready for TestFlight and the App Store (design)

Companion to [`030-app-store-readiness.md`](030-app-store-readiness.md). **Replay-canonical** with that decision.

## Context

The App Store and TestFlight both come with Apple's terms on top of Flim's licence, so both wait for the same permissions. TestFlight is not a way around the question.

## Product design

### Whose permission is needed

| Whose code                        | What is needed                                                                                                                              |
| --------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------- |
| Signal: libsignal and the other Signal repositories it uses                 | Written permission to distribute it in Flim through the App Store and TestFlight                                                            |
| Whisperfish: libsignal-service-rs | Confirmation that their permission covers the whole library, or a new one from its copyright holders                                        |
| Flim's own code                   | An additional permission under section 7 of the AGPL, published with the licence. Contributions are accepted only with the same permission. |
| Other dependencies                | Nothing for permissive licences. Anything under GPL, LGPL or AGPL is replaced or gets its own permission.                                   |

- The licence check in decision 002 makes sure that a new dependency cannot close this route unnoticed.
- Code under MPL-2.0 needs no permission. The obligation is to keep its source available, which public crates already are, to keep its notices, and to publish any file of it that Flim changes. Flim changes none.
- A permission must be in writing and from someone entitled to give it. It must cover this app and future versions, and TestFlight as well as the App Store.

### What to ask Signal

One request covers:

1. the licence exception for libsignal, with a suggested text. It names every Signal repository whose code is in Flim: `libsignal` (with its crates `zkgroup`, `signal-crypto`, `poksho` and the others), `SparsePostQuantumRatchet` (`spqr`) and `partial-default`. Which they are is read from `core/Cargo.lock` when the request is written.
2. whether Signal accepts an independent client that links as an extra device and identifies itself as Flim (decision 003)

The second question matters here because Apple may ask an app built on another company's service to show that it is allowed to use it. A yes to the first question does not answer it.

The request also says what Flim is: open source, free of charge for Signal's features, not using Signal's name or logo as its own, and open about being independent.

The same approach is used with Whisperfish, separately.

### Two routes from one source

|                                   | Ad hoc (decision 004)     | App Store Connect                                                       |
| --------------------------------- | ------------------------- | ----------------------------------------------------------------------- |
| Who                               | Registered testers        | TestFlight testers, later everyone                                      |
| Identifier, team, app group, push | The same                  | The same                                                                |
| Signing                           | Ad hoc profiles           | App Store profiles                                                      |
| Updates                           | Version file on `flim.me` | Apple's own. The version file still decides when an update is required. |
| Expiry note                       | When the profile expires  | None in the App Store. TestFlight shows its own.                        |

- The route is set when building. It changes only signing and the update and expiry texts, never features.
- Both routes use the identifier `me.flim` (decision 005). An app that is later published under another identifier is a new app to the phone.

### The lock

- The release script builds, signs and checks the App Store version for every release, and then stops.
- Uploading needs two things: a file in the repository that lists every permission in the table above, and an explicit choice by the person making the release.
- Apple's online checks also receive the app, so they count as uploading.
- The credentials for uploading are not stored in CI until the lock is opened.
- If a permission is withdrawn, the lock is closed again and Flim is taken off sale.

### Prepared in advance

Kept up to date in the repository, so that only the sending remains:

- listing texts and screenshots, following decision 029
- Apple's privacy details, which must agree with the privacy page (decision 028)
- the answers about encryption. Flim uses strong encryption, so check what Apple and export rules require.
- age rating and support address
- notes for Apple's reviewer

### Apple's review

The reviewer cannot use Flim without a Signal account on a phone. The notes therefore include:

- a short video of linking and the main features on a real phone
- a dedicated Signal test account, and how to get help with linking it during the review
- an explanation that Flim is independent, open source, and links as an extra device
- Signal's written answer, if there is one

Flim's transcription service has no account in the app (decision 027), so there is nothing to delete for it under Apple's account rules.

## Platform notes

- iOS: one release script with two export methods. Signing files and App Store Connect keys stay outside the repository.
- Repository: the permission texts and the list live in `licensing/`. The section 7 permission for Flim's own code is a separate file next to `LICENSE`, which stays unchanged.
- Site: `/apps/ios` gains the TestFlight and App Store links when they exist.
- From general knowledge, to be confirmed in App Store Connect: TestFlight builds expire after 90 days, and outside testers need a first review by Apple.

## Open issues

_(none)_

## History

- 2026-12-13: first write
- 2026-12-13: the licence check moved to decision 002
- 2026-12-16: reviewer notes no longer mention deleting a Flim transcription account (decision 027)
