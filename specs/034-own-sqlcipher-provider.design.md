---
decision: 034
slug: own-sqlcipher-provider
created: 2026-12-16
---

# 034 — Our own SQLCipher crypto provider (design)

Companion to [`034-own-sqlcipher-provider.md`](034-own-sqlcipher-provider.md). **Replay-canonical** with that decision.

## Context

SQLCipher asks a crypto provider for random bytes, HMAC, a key derivation, and AES-256 in CBC mode. Flim uses a provider written in Rust over the RustCrypto crates, so that no OpenSSL is built into the iOS app. It is about 200 lines, and the glue that connects it to SQLCipher's C interface is in the same fork and is MIT, as the rusqlite developers' work.

## Product design

### The request

Made once, in public, by the project owner, in a place the author reads.

1. **Where.** A pull request on `github.com/whisperfish/rusqlite`, against the branch `sqlcipher-custom-crypto`, that adds `license = "MIT"` to `sqlcipher-crypto-provider/Cargo.toml`. The fork has issues turned off, and a pull request is something the author can answer with one click. The same text goes as a comment on pull request 1, where the author started the work.
2. **What.** The text below.
3. **Reminder.** One, on the same pull request, 14 days after the request.
4. **Time allowed.** 30 days from the request. The dates of the request, the reminder and the answer go in this decision's History.

> **Title:** State the licence of sqlcipher-crypto-provider
>
> Hello, and thank you for the custom crypto provider for SQLCipher.
>
> I am building Flim, an open-source (AGPL-3.0) Signal client: github.com/panuhallfors/flim-messenger. Its database is encrypted by SQLCipher with your provider, so that no OpenSSL has to be built into the iOS app.
>
> The repository is MIT through its root `LICENSE`, and `libsqlite3-sys` says `license = "MIT"`. `sqlcipher-crypto-provider` has no `license` field and no licence file, and its code is new in the fork. May we treat it as MIT, and would you add `license = "MIT"` to its `Cargo.toml`? This pull request does exactly that.
>
> If you would rather use another licence, any permissive one works for us (MIT, Apache-2.0, BSD). If you do not wish to, that is fine too, and we will write our own provider, so please just tell us.
>
> Flim will ship this in an iOS app, through the App Store in time, so a clear licence statement from the author is what we need.
>
> Thank you,
> Panu Hällfors

### If the author states a licence

- Flim keeps the author's provider, unchanged. The licence check's clarification for it is removed, as the crate now declares its licence itself.
- The pin moves to the commit that carries the statement (decision 003), with the rest of the vendored copy.

### If no licence is stated in time

- **Where it lives.** A crate in Flim's own `core/`, with Flim's header. It is not in `core/vendor/`, which holds only other projects' code.
- **Wiring.** One patch to the vendored `libsqlite3-sys/Cargo.toml` points its optional dependency at the new crate. The glue file and its patches stay.
- **What it provides.** The same interface the glue calls today: random bytes; HMAC with SHA-1, SHA-256 and SHA-512; PBKDF2 with the same three; AES-256-CBC without padding; and the sizes and names SQLCipher asks for. They are built from RustCrypto crates with permissive licences.
- **Failure.** Wrong sizes and impossible input return SQLCipher's error code. They never panic across the C boundary.
- **Randomness.** From the operating system.

### Proof of sameness

- Known test values for HMAC, PBKDF2 and AES-CBC from their standards.
- A database file made by SQLCipher's own OpenSSL provider, with a fixed key and contents, kept in the tests: it must open and read the same. A database made by Flim's provider must open in the author's provider as well, while that copy is still vendored.
- The existing tests for decision 009 pass unchanged.

## Platform notes

- None. The provider is the same on both platforms.

## Open issues

None.
