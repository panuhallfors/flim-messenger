# Flim

Flim is an independent, open-source messenger for people with a Signal account. It links to the account as an extra device, and gives every voice message a title, a short summary and a transcript.

Flim is not made by or affiliated with Signal.

**Status:** specified, not yet built. The decisions are in [`specs/INDEX.md`](specs/INDEX.md).

## Repository

| Path | What |
|---|---|
| `specs/` | Decisions and designs, reference boards (`specs/boards/`) and logo masters (`specs/brand/`) |
| `core/` | Shared Rust core: Signal protocol, storage, sync, voice briefs |
| `ios/`, `android/` | Native apps on top of the core |
| `servers/` | Push relay, link helper, transcription service |
| `infra/` | OpenTofu for the servers |
| `website/` | [flim.me](https://flim.me) |

Only `specs/` and `website/` exist so far. The others are created when their first decision is implemented.

## Branches

- `dev`: daily work, tested here.
- `main`: what has been released. Moves forward only with a release, which is tagged.

## Agent skills

| Skill | Use for |
|---|---|
| [`decision`](.agents/skills/decision/) | Write or amend a decision |
| [`implement-decision`](.agents/skills/implement-decision/) | Implement a decision |
| [`verify-decision`](.agents/skills/verify-decision/) | Verify a decision, with Xcode on the Mac where needed |
| [`review-for-bugs`](.agents/skills/review-for-bugs/) | Review the session's work |

## Licence

[AGPL-3.0](LICENSE). Copyright Panu Hällfors. The Flim name and logo are not covered by the licence.
