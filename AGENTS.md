# AGENTS.md — Flim

Flim is an independent, open-source (AGPL-3.0) messenger that links to an existing Signal account as an extra device. This repository holds everything: decisions, the shared Rust core, the iOS and Android apps, the servers and the website.

We build for **iOS and Android** only, iOS first. Consider both when designing, even where Android is still deferred. There is no web or desktop app.

## Layout

```
specs/       # decisions, designs, boards/, brand/, future/ (notes that are not decisions)
core/        # shared Rust core (decision 002)
ios/         # iOS app
android/     # Android app, later
servers/     # relay/, link-helper/, transcription/ (decisions 022, 008, 027)
infra/       # OpenTofu (decision 007)
licensing/   # permissions for the App Store (decision 030)
website/     # flim.me (decision 028)
```

A directory is created when the first decision that needs it is implemented. `MAINTENANCE.md` lists the chores to do every now and then; update its dates when you do one. `MANUAL-TESTS.md` lists the checks that need a person, a phone or a second account; record their results in the decisions. A component may have its own `AGENTS.md` with conventions for its language; follow it there.

## Git

- `dev` is for daily work, `main` for what has been released. No feature branches by default.
- `main` moves forward only with a release, which is tagged.
- A change and the decision status it affects go in the same commit where practical.
- The repository is public. Never commit secrets, personal data, real messages or testers' device identifiers.
- Never read or print files that hold secrets, also not through a script or a search. They are listed in `.claude/settings.json` and `.cursorignore`, which are kept in step with each other and with `.gitignore`. To see what such a file should contain, read its `*.example`.

## Decisions

A **decision** (`specs/NNN-slug.md`) is intent plus acceptance criteria. Its `.design.md` is the detailed description of behaviour: flows, interaction, protocol, data. Replaying the decisions in order gives the same product, though not the same source code. That is how Android will follow iOS.

| Path | Role |
|---|---|
| `specs/INDEX.md` | Ordered log with status |
| `specs/DECISION-TEMPLATE.md`, `DESIGN-TEMPLATE.md` | Copy these |
| `specs/NNN-slug.md` | Intent and acceptance. Numbers are never reused or changed. |
| `specs/NNN-slug.design.md` | Design. Needed unless the decision is trivial. |
| `specs/boards/` | Reference drawings. Decision 006 lists which decision owns each. A later decision names its own. |

- One intent per decision. A later number wins.
- No behaviour without a decision. If the scope grows while implementing, write a new decision.
- **Same intent and design, clearer wording:** edit in place and add a History line.
- **Different intent or design, before any component has started implementing:** also edit in place, with a History line that says what changed.
- **Different intent or design, after implementation has started:** a new decision with `amends:`. The old one is left as it was, even if it is now partly out of date.
- "Started" means that any component is `implementing`, `built` or `done`. From then on, only these may change in the files: status, acceptance ticks, Verification, History, and wording that does not change the meaning.
- A decision never asks for its own text to be filled in or updated later, such as dates, lists or values. What is decided later goes in the later decision.
- Acceptance describes outcomes, not mechanism.
- Platform notes (paths, types, toolkits) are not canonical. The rest of the design is.
- **Open issues** are only for questions about that decision, and are normally empty. They are not a backlog.
- **Prove early** lists assumptions that could overturn a decision. Check them first, in the real code, when implementing it. If one fails, stop and discuss before working around it.

Use `/decision` to write one, `/implement-decision` to build it and `/verify-decision` to confirm it.

Status is per component (`core`, `ios`, `android`, `server`, `site`), in the decision and in `INDEX.md`. A decision starts as `draft` and becomes `accepted` when the user approves it. Only `accepted` components are implemented. A component becomes `implementing` when its own work starts, not earlier, and `built` when the code is written and the tests that can run without the Mac, a real phone or live Signal pass. Later decisions can build on it from then on. It is `done` when its acceptance has been verified and the work is committed to `dev`.

## Verification

- Put logic in the core and test it there, without a network or a phone.
- Name tests after the decision they cover.
- Live tests against Signal use dedicated test accounts, never a personal one, and only the amount of traffic a normal user would cause.
- Xcode and simulators run on the Mac host, in the same checkout.

# Coding conventions

- New source files carry `Copyright <year> Panu Hällfors` and `SPDX-License-Identifier: AGPL-3.0-only`. Keep the existing header in any file taken from another project, and check that its licence fits AGPL-3.0.
- Do not add a GPL, LGPL or AGPL dependency without asking: it could close the route to the App Store (decision 030).
- Never upload a build to Apple, or run a check that sends it one, while decision 030's lock is closed.
- Logic that both platforms need belongs in the core, not in the apps.
- The core returns states and reasons. User-facing text lives in the apps' string catalogs, in English and Finnish (decision 005).
- Never log message content, names, phone numbers, keys, tokens or push addresses. Account identifiers are shortened.
- Nothing is sent to a third party unless a decision says so. No analytics or crash reporting services.
- Dependencies on libsignal and libsignal-service-rs are pinned to exact versions (decision 003).
- Swift: no `@unchecked Sendable` or `nonisolated(unsafe)`.
- Prefer reuse to copied logic, constants or types.
- No fallbacks for old endpoints, codes or statuses, and none outside the agreed decision or plan, unless asked for. Backward compatibility between the apps and our own servers is allowed, since their versions can differ.
- Fix the cause, not the symptom.

# Persistent memory (Mem0)

Mem0 stores facts that should survive sessions, machines, and tools (Cursor, Claude Code, Codex, …), and retrieves them by meaning.

Memory is for what the repo does **not** already say. Anything that belongs in the README, `AGENTS.md`, an ADR, or a code comment goes there instead — the agent can read those. Use Mem0 for the undocumented residue of working on the project: why an approach was dropped, what broke last time, how this person wants to work.

## Scope: `user_id`

Always pass `user_id` explicitly on `add_memory`, `search_memories`, and `get_memories` — don't rely on the server default.

| Kind of fact                                                        | `user_id`                    | Examples                                                 |
| ------------------------------------------------------------------- | ---------------------------- | -------------------------------------------------------- |
| Tied to **this codebase / product**                                 | `flim`                       | “we already tried X”, past bug hunts, local setup quirks |
| Generic information about the world, person independent of any repo | (empty, do not pass user_id) | “prefers query-level fixes over caching”, review style   |

## When to read

At session start, and before refactors, debugging, or anything the project has plausibly been through before, call `search_memories` with `user_id` and a query built from the goal plus likely keywords (auth, database, module name). Read it as context alongside the repo docs, not as a replacement for them.

## When to write

After something is settled that a fresh session would otherwise rediscover the hard way — not after every message. One durable sentence beats a transcript.

Also when committing, consider if something should be stored in Mem0.

Store things like:

- **Rejected approaches and why** — “Tried caching the `/users` payload; reverted because tenant data went stale.”
- **Debugging history** — “`/users` slowness was an N+1 in `UserService.getAll`; check eager loading first if it regresses.”
- **Rationale behind a documented choice**, where only the choice itself is written down.
- **Environment and workflow gotchas** — flaky test that needs a rerun, a local setup step that isn't in the README.
- **How the user wants to work** — review style, tolerance for refactors, preferred fix depth.

If the fact is really project documentation (architecture, API contract, coding standard), write it into the repo and skip Mem0.

## How to write

`add_memory`:

- `content` — a standalone fact the next session can use without this chat. Include the _why_ when it affects future edits.
- `user_id` — `flim`, or omitted for person-level facts (table above).
- Optional `metadata`, e.g. `{ "kind": "rejected" | "gotcha" | "rationale" | "preference", "area": "auth" }`.

## Tools

| Tool                                             | Use                                        |
| ------------------------------------------------ | ------------------------------------------ |
| `search_memories`                                | Semantic recall for the current task       |
| `add_memory`                                     | Persist a new durable fact                 |
| `get_memories`                                   | List what's already stored for a `user_id` |
| `get_memory` / `update_memory` / `delete_memory` | Correct a specific record                  |

## Commits

Use Conventional Commits.

## Semantic review preferences (Jev)

`jev-pref.json` holds the rules above that a reviewer can judge from a diff alone. `npx jev-pref review` needs `TYPESAFE_API_KEY`.

### Jev preference review

After a substantial bout of implementation work, run:

    npx jev-pref review --hunks

Treat the result as an independent semantic review of the current diff.
Jev accepts at most 30k input tokens, so run the review while the change is
still small. `--hunks` keeps each request focused and independently bounded.
For broad changes, review logical slices with `--include`/`--exclude`.

- Fix blocking findings and rerun the review.
- Consider every advisory finding; address it or explain why it does not apply.
- Continue normally after approval.
- Treat exit code 2 as a setup or infrastructure error, never as approval.
- Stop after 3 review/fix iterations and ask the user how to proceed.

Shared review preferences are defined in `jev-pref.json`; optional personal
preferences are layered from gitignored `jev-pref.local.json`.

### Keep Jev preferences synchronized

Jev preferences are derived from the project's development guidance. Whenever
you make a meaningful change to this file, another agent instruction file,
coding conventions, architecture guidance, or similar project policy, run:

    npx jev-pref sync

Follow its reconciliation instructions. Update Jev preferences when the changed
guidance adds, removes, weakens, strengthens, or otherwise changes a semantic
rule that can usefully be judged from a code change.

Do not mechanically translate every instruction into a Jev preference. Encode
only externally defined conditions that can be judged from evidence in the
review input. Prefer concrete yes/no conditions or fixed user-defined labels.
Do not ask Jev whether code is broadly good, clean, simple, idiomatic, safe, or
well-designed. Keep procedural guidance in agent files, use deterministic
tooling for rules it can decide reliably, and ask the user when observable
criteria or the intended mapping are ambiguous.

Likewise, when changing Jev preferences, check whether the corresponding human-
readable project guidance should also change.

Shared policy lives in `jev-pref.json`. Optional personal additions and same-id
overrides live in gitignored `jev-pref.local.json`.
