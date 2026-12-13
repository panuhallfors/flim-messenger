---
decision: 025
slug: custom-server-transcription
created: 2026-12-13
---

# 025 — Transcription with a custom server (design)

Companion to [`025-custom-server-transcription.md`](025-custom-server-transcription.md). **Replay-canonical** with that decision.

## Context

Implements decision 023's contract. Also used for the check in decision 024, with the sample clip and no chat context.

## Product design

One attempt is two requests, in order. If either fails, there is no result.

### 1. Transcript

`POST {transcription address}/v1/audio/transcriptions`

- Multipart form: `file` (the audio), `model`, `response_format=json`.
- `Authorization: Bearer <transcription key>`.
- Accepts JSON with a `text` field, or plain text. An empty transcript is an unusable answer.
- No `language` is sent. The server detects it.

### 2. Title and summary

`POST {summary address}/v1/chat/completions`

- JSON body: the summary model and the two messages below.
- `Authorization: Bearer <summary key>`.
- The answer must be JSON with text fields `title` and `summary`. This is asked for only in the prompt, because not every service supports a JSON mode. Empty strings are allowed. Anything else is an unusable answer.

### Addresses

Before use:

1. Remove slashes at the end.
2. Remove `/audio/transcriptions` or `/chat/completions` if the user pasted a full address.
3. If it ends with `/v1`, add the rest of the path. Otherwise add `/v1` first.

Only `https`. An `http` address counts as wrong settings, and no request is made. Redirects to another host are not followed, so a key never goes elsewhere.

### Prompts

The same on every platform, and part of the app. Changing what they ask for (limits, voice, language, or more than a title and summary) needs a new decision.

### System message (exact)

```
Below is a transcription of a voice message from a person to another person, with optional surrounding chat context. Please create a title (maximum four words, maximum 35 characters), and a short summary (the summary should be maximum four short sentences, and maximum 20 words, and maximum 160 characters) about what is covered in the message. Write both the title and the summary in the same language as the voice message transcript. Use the same tone of voice as the sender has in the original voice message; if the original message is informal, then also write informally. Do not refer to who is the one sending the message (example: instead of saying 'The speaker likes roses', just write 'I like roses'). Only capitalize the first letter of the title (apart from names of course). If you cannot find the title, just write an empty string. If you cannot find the summary, just write an empty string. Use the chat context only to place what was said; do not invent spoken words that are not in the transcript. Reply with only a JSON object with string fields "title" and "summary", and nothing else.
```

### User message (exact shape)

Built by the app each call, in this order:

```
Transcript:
<transcript>

Chat context:
Reply target: <yes|no>
Sender: <display name>
Text: <context item text>

Sender: <display name>
Text: <context item text>
…
```

- `Transcript:` is always present (the non-empty string from step 1).
- `Chat context:` lists the reply target first when there is one (with `Reply target: yes` on that item only), then the recent messages from decision 023, oldest of those first. Each item is one `Sender:` / `Text:` pair. For messages without text, `Text` is the kind from decision 023. If there is no context, still include the `Chat context:` heading with no items under it.

### Failures

| What happens | Failure (decision 023) |
|---|---|
| No answer, timeout, dropped connection | No answer |
| 401, 403 | Sign-in refused |
| 429 that clearly says the allowance is used up | Allowance used up |
| Other 429 | Too many requests |
| 400, 404, 422 | Wrong settings |
| Other errors | Service fault |
| Success, but not what was asked for | Unusable answer |

The more specific row wins.

Cancelling stops both requests.

## Platform notes

- Core: plain HTTPS, separate from the connection to Signal. The code that calls the service is a small library that Flim's own transcription service uses too (decision 027). Keys come from secure storage for each attempt, and are never logged.

## Open issues

_(none)_

## History

- 2026-12-13: first write
- 2026-12-13: the code that calls the service is a library shared with decision 027
