# Maintenance

Chores to do every now and then. Decisions say what Flim does; this says what keeps it healthy. When you do one, change its **Last done** date in the same commit. A chore that turns into real work, or into a change of behaviour, becomes a decision.

Dates are `YYYY-MM-DD`. `never` means it has not been done yet.

## Security

| Chore | Every | How | Last done |
|---|---|---|---|
| Known vulnerabilities in dependencies | month, and before a release | `cargo deny check advisories` in `core/` and each Rust server; read the findings, do not only silence them | 2026-12-20 |
| Licences | each new dependency, and before a release | `cargo deny check licenses`. The exceptions in `core/deny.toml` need the project owner's approval (decisions 002, 030) | 2026-12-20 |
| Secrets in the repository | before a release | Search the history and the tree for keys, tokens and device identifiers (`AGENTS.md`: the repository is public) | never |
| Rotate secrets | year, or at once after a leak | Push keys, server credentials, API keys. The owner runs this; agents do not open the files | never |
| Apple certificates, profiles and push keys | 2 months before each expires | Check the expiry dates in the developer account | never |
| Server operating system and packages | month | Update the servers; check that the firewall rules are what `infra/` says | never |
| Backups and restore | quarter | Restore one server's data to a scratch machine | never |

## Libraries

| Chore | Every | How | Last done |
|---|---|---|---|
| libsignal and libsignal-service-rs pins | quarter, and when Signal announces a protocol change | Read upstream's changes (the gRPC move began in November 2026). Update both pins together, with the patches in `core/vendor/patches/`, then run the Signal checks of decisions 003 and 021 | never |
| Vendored libsignal-service-rs | with the pins | Compare with upstream for fixes. Check whether each patch is still needed or has gone upstream | never |
| Vendored SQLCipher binding | quarter | Check Whisperfish's fork and upstream for SQLCipher and SQLite security releases, and for a fix of the `c_char` patch | never |
| Licence of the SQLCipher crypto provider | 2026-12-30 reminder, 2027-01-15 deadline | Decision 034: if the author of `sqlcipher-crypto-provider` has not stated a licence on `github.com/whisperfish/rusqlite/pull/4`, post the reminder, then write our own provider | never |
| Signal's root certificates | when Signal's certificate is renewed, and each quarter | Compare `core/vendor/libsignal-service-rs/certs/` with libsignal's. The link helper and `check-signal.sh` use the same files | never |
| Other Rust dependencies | month | `cargo update` on a trial run, `cargo test`, read the changelogs of what moved | never |
| UniFFI | with each Rust update | Keep the version exact, as the generated Swift must match the library | never |
| Rust toolchain | each stable release, within a month | Update `core/rust-toolchain.toml`; run the full checks | never |
| Swift packages and XcodeGen | quarter | Update the pins in `ios/`, run the tests | never |

## Platforms

| Chore | Every | How | Last done |
|---|---|---|---|
| Xcode and the iOS SDK | each major release (September) | Build with the beta before the release. Check the notification extension's memory and 20 second behaviour again (decisions 002, 022) | never |
| Minimum iOS version | each major release | Decide whether to raise it (decision 004). That is a decision, not a chore | never |
| App Store rules | before each submission | Re-read the review guidelines against decision 030 | never |
| Signal's own changes | month | Linked devices, the message request flow, the hidden field: check with the test accounts that all of decisions 003, 015 and 021 still hold | never |

## Accounts and tests

| Chore | Every | How | Last done |
|---|---|---|---|
| Test accounts | quarter | Still exist, not blocked or deleted, and used only as `AGENTS.md` allows | never |
| Linked devices of the test accounts | quarter | Remove devices left by failed linking attempts (Signal allows a few) | never |
| Domains and certificates | 2 months before they expire | flim.me and the servers' certificates | never |
| Cloud bill and unused resources | month | Servers made for a check and not deleted, such as the data centre test of decision 008 | never |
