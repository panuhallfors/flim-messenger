---
decision: 003
slug: signal-compatibility
created: 2026-12-13
---

# 003 — Keeping up with Signal (design)

Companion to [`003-signal-compatibility.md`](003-signal-compatibility.md). **Replay-canonical** with that decision.

## Context

Flim depends on three things that move on their own: Signal's servers, libsignal and libsignal-service-rs.

## Product design

### Update rhythm

- Dependencies are pinned to exact versions. Builds never pick up a new version on their own.
- At least **once a month**, the pins are raised, the tests run, and a release is made if anything changed. Security fixes do not wait.
- No Flim release in use should be more than **two months** old.
- Fixes to libsignal-service-rs are offered upstream. A patched copy is kept only until they are accepted.

### Release check

Before each release, with dedicated test accounts: link, send and receive in both directions with current official apps on iOS, Android and Desktop, in a direct chat and a group, including a voice message, a reaction and a deletion.

### Knowing about updates

- `flim.me` hosts a small static file with the newest version and the oldest version that still works, per platform.
- The app reads it at most once a day. The request carries no identifier.
- **Newer version exists:** a quiet row in Settings and one dismissible note on the chat list.
- **Too old, or Signal rejects the version:** a banner on the chat list that cannot be dismissed, with the way to update. Sending is off, and saved messages stay readable.

### Telling problems apart

| Situation | What the user sees |
|---|---|
| No connection | Quiet "Waiting for network" |
| Signal unreachable | Quiet "Can't reach Signal", with automatic retries |
| Version rejected | Update required |
| Device unlinked | Decision 009 |

Retries back off, so a fault on Signal's side does not turn Flim into extra load.

## Platform notes

- Core: the client name sent to Signal is `Flim` with version and platform.
- Site: the version file is part of decision 028's tree, and is updated as part of a release.

## Open issues

_(none)_

## History

- 2026-12-13: first write
