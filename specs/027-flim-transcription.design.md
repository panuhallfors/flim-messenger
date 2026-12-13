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

### Accounts

- The account is an email address. The app sends it, the service emails a one-time code, and the app exchanges the code for a **session**.
- A new address makes an account, an existing one signs in. The answer is the same for both until the code is entered.
- Codes last 10 minutes, work once, and are limited in number of tries and requests.
- Signing out ends the session. The user can delete the account in the app, which erases everything about it.

### Plans

- A brief needs a plan with allowance left.
- A valid promo code gives the account a **free plan**: 100 briefs per day, counted from midnight UTC. Only successful briefs count.
- Other phones signed in to the same account share its plan.
- Room is left for bought plans, but the service does not check any purchases yet.

### Making a brief

One HTTPS request per attempt, with the audio, the chat context (decision 023) and the session. The app does not choose models or send prompts.

1. Check the session and the allowance.
2. Refuse audio longer than **30 minutes**.
3. Transcribe with Cortecs, model **faster-whisper-large-v3**.
4. Make the title and summary with Cortecs, model **ministral-8b:latest**, preferring the fastest provider. The service has its own prompts, with the same limits and rules as decision 025.
5. Return title, summary and transcript.

Cortecs is told to use only EU-based providers, and only ones that neither store the content nor train on it.

### What is kept

| Kept | Not kept |
|---|---|
| Email, sessions, plan, daily count, used promo codes | Audio, transcripts, titles, summaries, chat context |
| Network addresses for at most 30 days, for limiting abuse, not tied to any brief | Which messages were processed, or whose they were |

Content is never written to disk or to a log.

### Logs and backups

Accounts and plans have to survive a fault, so the rules differ from those of decision 007:

- **A PostgreSQL service of its own**, not shared with the relay, because backups cover the whole service.
- **Backups:** daily, encrypted, in the EU, kept for 14 days. A deleted account is gone from the backups after that.
- **Network addresses** are logged for at most 30 days, for limiting abuse and finding faults. They are not connected to an account or a brief.
- Audio, text, email addresses and sessions are never logged.

Everything else in decision 007 applies.

### Failures

| What happens | Failure (decision 023) |
|---|---|
| No answer, timeout, dropped connection | No answer |
| 401, 403 | Sign-in refused |
| 429 that says the allowance is used up | Allowance used up |
| Other 429 | Too many requests |
| Audio longer than 30 minutes | General, with "This voice message is too long." |
| Other errors | Service fault |
| Success without all three fields | Unusable answer |

"Wrong settings" is not used, because there is nothing for the user to fix.

## Platform notes

- Server: `servers/transcription/`, at `summaries.flim.me`. Rust, with Axum for the web service and SQLx for the database: a managed PostgreSQL service of its own. Resend for email, over its plain HTTP interface. It gets its own use of decision 007's service module, which may need a larger worker.
- Shared with the core, as a small library of its own without any Signal code: calling an OpenAI-compatible service and reading its answers (decision 025), the title and summary limits and the failure kinds (decision 023), and the format of requests and answers between the app and this service. The prompts are not shared: the service has its own.
- The public name on the website is **Flim Summaries**.

## Open issues

_(none)_

## History

- 2026-12-13: first write
- 2026-12-13: the service is written in Rust instead of NestJS, and shares code with the core
- 2026-12-13: own rules for logs, backups and the database
