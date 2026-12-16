---
decision: 027
slug: flim-transcription
created: 2026-12-13
---

# 027 — Flim's transcription service (design)

Companion to [`027-flim-transcription.md`](027-flim-transcription.md). **Replay-canonical** with that decision.

## Context

This is the only Flim server that receives message content (decision 001). It runs on decision 007's platform, separate from the relay and the link helper: they share no data, and no identifier connects them.

## Product design

### Invitation codes

- The app sends the invitation code as the credential on every request. There is no email, one-time email code, session or account.
- Each code is a long random secret. The server stores a **hash** of it, never the code itself and never an email address.
- The same code can be used on more than one phone.
- A check before the method turns on confirms the code without sending a voice message. It tells the app whether the code is unknown or revoked, and both are refused.
- Removing the method, or erasing the phone's data, forgets the local code only. It does not revoke the code on the server.

### Making a brief

One HTTPS request per attempt, with the audio, the chat context (decision 023) and the invitation code. The app does not choose models or send prompts.

1. Check that the code is valid and not revoked.
2. Refuse audio longer than **30 minutes**.
3. Transcribe with Cortecs, model **faster-whisper-large-v3**.
4. Make the title and summary with Cortecs, model **ministral-8b:latest**, preferring the fastest provider. The service has its own prompts, with the same limits and rules as decision 025.
5. Return title, summary and transcript.

Cortecs is told to use only EU-based providers, and only ones that neither store the content nor train on it (strict zero-data retention).

### What is kept

| Kept | Not kept |
|---|---|
| Hashes of invitation codes, and whether each is revoked | The codes themselves, email addresses, sessions, plans |
| Network addresses for at most 30 days, for limiting abuse, not tied to any brief | Audio, transcripts, titles, summaries, chat context, and which messages were processed |

Voice messages and the text made from them are never written to disk or to a log. A revoked code's hash is kept so the code stays revoked.

### Admin tool

A one-off Kubernetes Job, started with kubectl, using the transcription image. It is not an OpenTofu resource, not part of the public service, and not in the app. The operator reads the output with `kubectl logs`.

- **Generate** shows the code once, and an id used to revoke it later. That output may be logged. The code cannot be shown again.
- **Revoke** by that id. Later requests with the code are refused, and the hash is kept so the code stays revoked. The code is not logged.
- **Remove** deletes the hash. Backups then drop it within 14 days. After that the code is treated as unknown. The code is not logged.
- It does not collect email addresses.

### Logs and backups

Invitation codes have to survive a fault, so the rules differ from those of decision 007:

- **A PostgreSQL service of its own**, not shared with the relay, because backups cover the whole service.
- **Backups:** daily, encrypted, in the EU, kept for 14 days.
- **Network addresses** are logged for at most 30 days, for limiting abuse and finding faults. They are not connected to a code or a brief.
- Audio and text are never logged. An invitation code may appear only in the log of the Job that generated it, and nowhere after that.

Everything else in decision 007 applies.

### Failures

| What happens | Failure (decision 023) |
|---|---|
| No answer, timeout, dropped connection | No answer |
| 401, 403 | Sign-in refused |
| Other 429 | Too many requests |
| Audio longer than 30 minutes | General, with "This voice message is too long." |
| Other errors | Service fault |
| Success without all three fields | Unusable answer |

"Wrong settings" and "Allowance used up" are not used for Flim's service: there is no plan, and a bad code is sign-in refused.

## Platform notes

- Server: `servers/transcription/`, at `summaries.flim.me`. Rust, with Axum for the web service and SQLx for the database: a managed PostgreSQL service of its own. It gets its own use of decision 007's service module, which may need a larger worker.
- Shared with the core, as a small library of its own without any Signal code: calling an OpenAI-compatible service and reading its answers (decision 025), the title and summary limits and the failure kinds (decision 023), and the format of requests and answers between the app and this service. The prompts are not shared: the service has its own.
- The public name on the website is **Flim Summaries**.

## Open issues

_(none)_

## History

- 2026-12-13: first write
- 2026-12-13: the service is written in Rust instead of NestJS, and shares code with the core
- 2026-12-13: own rules for logs, backups and the database
- 2026-12-16: invitation codes replace email accounts and plans; Resend removed; strict ZDR stated
- 2026-12-16: codes are long random secrets; the admin command can revoke or remove a hash; it is not on the public service
- 2026-12-16: the admin tool is a kubectl Job; a code may be logged only when it is generated
