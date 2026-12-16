---
decision: 024
slug: transcription-setup
created: 2026-12-13
---

# 024 — Transcription setup (design)

Companion to [`024-transcription-setup.md`](024-transcription-setup.md). **Replay-canonical** with that decision.

## Context

Boards: S05, S29, S61–S67. The contract all methods follow is in decision 023.

## Product design

### Choosing (S61)

Settings › Transcription opens the choice:

| Method             | What the user is told                                                                                                                                     |
| ------------------ | --------------------------------------------------------------------------------------------------------------------------------------------------------- |
| **On this device** | What Flim recommends. Nothing leaves the phone, so the voice message stays private. Quality depends on your phone's capabilities.                         |
| **Custom server**  | A service you choose. The voice message and a few messages around it are sent there. Only use a service you trust.                                        |
| **Flim**           | Flim's own service in the EU, with strict zero-data retention. The voice message and a few messages around it are sent there, and nothing is kept. Available only with an invitation code. |

All three also say that this includes voice messages other people send to you.

- Tapping one starts its setup. The method in use changes only when setup is finished.
- The method in use is marked, and tapping it shows its finished setup.
- Switching keeps the other methods' setup.

### On this device

- Turned on with one confirmation, after the note that quality depends on the phone's capabilities.
- If the phone cannot do it, the choice is disabled with the reason from decision 026. If the phone is still preparing, it says so.

### Custom server (S66, S67)

The screen first explains, for someone who has never done this: Flim needs an account at a service that can listen to a voice message and write a short summary. Any service with an OpenAI-compatible API is fine.

1. Open the service's page for **API keys**, create one, and paste it here. It is usually shown only once.
2. Paste the **address** of its API.
3. Copy the names of two **models**: one that listens and one that writes.

| Example            | Where the key is                          | Address                     |
| ------------------ | ----------------------------------------- | --------------------------- |
| Berget             | console.berget.ai                         | `https://api.berget.ai/v1`  |
| Cortecs (European) | cortecs.ai › Credentials › Create API key | `https://api.cortecs.ai/v1` |

- One address and one key cover both jobs. If the user gives a different address for the summary, a second key field appears, set to "same key". Nothing suggests that one company's key is sent to another unless the user chooses that.
- A saved key is never shown again in full.
- **Saving runs a check** with a short sample clip that comes with the app, and no chat context. It never uses a real message.
  - It works: the returned title and summary are shown, and the method is turned on.
  - It fails: the fields stay, and the reason is shown with decision 023's texts. An earlier working setup stays in use.
  - Leaving the screen cancels the check.

### Flim (S62–S65)

1. **Invitation code.** The user pastes it. A check confirms it with Flim's service (decision 027) and does not send a voice message.
2. **In use:** the method is on. The screen can remove the code, which turns the method off.

- An unknown code and a revoked one are told apart, and the method stays off.
- A saved code is never shown again in full.
- Leaving before the check succeeds does not turn the method on.
- There is no email account, plan, or purchase.

### Asking after linking (S05)

- The last step, after notifications. Skipped if a method is already in use.
- Explains in two sentences what voice messages get. "Choose a method" opens the choice, "Not now" opens the chats.
- Never shown again after either.

### The first voice message (S29)

- The first voice message on screen while no method is in use, sent or received, has a clear block with "Set up transcription".
- It is shown once per phone. Later ones have decision 023's quiet line with "Set up".
- Finishing setup makes the brief for the voice message the user came from. Others already in Flim are left alone, and can be done from the message menu (decision 023).

## Platform notes

- Keys and the Flim invitation code are kept in the Keychain or Keystore, never in ordinary settings. Two custom-server keys are stored separately.
- None of this is synced to the Signal account.

## Open issues

_(none)_

## History

- 2026-12-13: first write
- 2026-12-13: after setup, older voice messages get a summary only on request
- 2026-12-16: on this device first and recommended; Berget then Cortecs as examples; Flim by invitation code only; no plans or in-app sales
- 2026-12-16: an unknown invitation code and a revoked one are told apart; a saved code is not shown again in full
