# Vendored code

Copied from other projects, with their licences and headers. Change it only through a patch in `patches/`, so that the pin can be raised (decision 003) and the changes offered upstream.

| Directory | Upstream | Commit | Why a copy | Left out |
|---|---|---|---|---|
| `libsignal-service-rs/` | github.com/whisperfish/libsignal-service-rs | `e4b545d588102fb21782c88cfef8e2e9f29d45d4` | Patches below | Nothing |
| `sqlcipher/` | github.com/whisperfish/rusqlite | `2a42b3354c9194700d08aa070f70a131a470e7dc` | Does not compile where C's `char` is unsigned, such as arm64 Linux | Everything but `libsqlite3-sys/`, `sqlcipher-crypto-provider/` and `LICENSE`; plain SQLite sources and pre-made bindings |

Patches apply with `patch -p1` inside the directory, in order:

| Patch | Needed by |
|---|---|
| `libsignal-service-0001-flim-data-field` | Decision 021 |
| `libsignal-service-0002-finish-link` | Decision 008 |
| `libsignal-service-0003-urgent-flag` | Decision 021 |
| `libsignal-service-0004-test-servers` | Decision 002 (tests against a fake Signal server) |
| `libsignal-service-0005-provisioning-pipe` | Decision 009 (the account is known before the device registers) |
| `libsignal-service-0006-storage-item-ids` | Decision 008 (which stored record is which) |
| `sqlcipher-0001-c-char` | Decision 002 |
