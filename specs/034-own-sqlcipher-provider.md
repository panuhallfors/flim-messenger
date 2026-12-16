---
id: 034
slug: own-sqlcipher-provider
title: Our own SQLCipher crypto provider if the licence stays unstated
kind: technical
status:
  core: draft
created: 2026-12-16
amends: []
---

# 034 — Our own SQLCipher crypto provider if the licence stays unstated

## Intent

Flim's encrypted database uses a small crypto provider that states no licence. Flim asks its author to state one. If no licence is stated in time, Flim carries a provider of its own, so that nothing it ships rests on unstated terms.

## Acceptance

- [ ] The author of the provider has been asked in writing, in public, to state its licence, and the request and every answer are recorded here.
- [ ] If a permissive licence is stated in time, Flim keeps using the author's provider, and the licence check no longer needs a clarification for it.
- [ ] If none is stated in time, Flim's database is encrypted by a provider that is part of Flim's own code, under the project's licence, and the licence check passes without a clarification for a crate whose licence is not stated.
- [ ] Either way, a database written before the change opens after it, and the other way round, with the same key.
- [ ] Either way, the provider gives SQLCipher the same results as SQLCipher's own standard provider, shown with known test values.

## Non-goals

- Changing the database's format, key handling or settings (decisions 002 and 009).
- Replacing SQLCipher, or moving to OpenSSL.
- Taking over the author's other work, or offering ours upstream before the author has answered.

## Notes

- 2026-12-16: the provider is `sqlcipher-crypto-provider`, in `github.com/whisperfish/rusqlite`, branch `sqlcipher-custom-crypto`. Its `Cargo.toml` has no licence field and the crate has no licence file; the repository's root licence is MIT, for the rusqlite developers. It was written by one person in February 2026.
- The fork has issues turned off. Its pull request 1 is marked "do not merge" and meant as discussion before something is sent to rusqlite itself. Pull request 2 (aarch64) and 3 (Windows) are open and unanswered.
- This is a different question from the licence exceptions for libsignal and UniFFI in decisions 002 and 030.

Design: [`034-own-sqlcipher-provider.design.md`](034-own-sqlcipher-provider.design.md)

## Verification

### core

- Tests: none yet

## History

- 2026-12-16: draft
- 2026-12-16: request sent as pull request 4 on `whisperfish/rusqlite` (`github.com/whisperfish/rusqlite/pull/4`). Reminder due 2026-12-30. Time allowed ends 2027-01-15.
