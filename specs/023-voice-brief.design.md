---
decision: 023
slug: voice-brief
created: 2026-12-13
---

# 023 — Voice message title, summary and transcript (design)

Companion to [`023-voice-brief.md`](023-voice-brief.md). **Replay-canonical** with that decision.

## Context

Looks: decision 006. Player: decision 017. Board S34 shows every state.

## Product design

### What the message shows

- **Title:** one line, at most **40 characters**.
- **Summary:** at most **170 characters**.
- **Transcript:** the full text.

The title is always visible once there is a result. Under it is either the summary (at first) or the transcript, never both. Tapping the text or the small chevron switches between them. The chevron points down with the summary and up with the transcript. Selecting text with a long press does not switch.

The character limits are hard. Longer texts are cut with "…" wherever Flim shows them, and in the visible reply to people without Flim.

The transcription methods are asked for a little less, because language models do not count exactly: a title of at most 4 words and 35 characters, and a summary of at most 4 short sentences, 20 words and 160 characters (decision 025). Those are only instructions: nothing is cut because of them.

Until there is a result, the place shows "Making a summary…". Waiting for the sender and making one locally look the same.

The chat list, notifications and search use the title once it is there. The notification of a new voice message waits up to 20 seconds for it (decision 020).

### Sending

1. The voice message is sent at once, marked "brief expected" (decision 021), but only if a transcription method is in use.
2. The sending device starts making the brief.
3. When it is ready, it is kept on the device and shared once.

| Chat                                           | What is sent                                                               |
| ---------------------------------------------- | -------------------------------------------------------------------------- |
| Everyone is known to use Flim                  | Hidden message with title, summary and transcript                          |
| Someone is not, setting on                     | One visible reply with title and summary, and the same Flim data inside it |
| Someone is not, setting off, or not chosen yet | Hidden message only                                                        |

**Only within 1 minute of sending the voice message.** This applies to everything sent by itself. A summary that came later could end up far below the voice message, and would add little. A result that is ready later stays on the sender's phone.

If sharing fails, the same result is sent again within that minute. It is not made again.

If making it fails within the minute, Flim users get a hidden "No brief" (decision 021), so their apps do not wait in vain. It does not say why.

### The visible reply

A reply to the voice message, with this text:

```
Summary by Flim Messenger

<title>

<summary>
```

- The first line comes from the sender's app language, and is first so that the rest does not read as typed by the sender.
- If the title or summary is empty, it is left out. If both are, nothing visible is sent.
- Official apps show it as an ordinary reply, including the sender's own Signal app.
- Flim folds it into the voice message. It is never a row of its own, does not count as unread and does not notify.

### The setting and the question

- **"Send summaries to people without Flim"** (decision 019) is **Ask** at first, and On or Off once the user has chosen.
- While it is Ask, **no visible reply is sent by itself**. Everything else works as when it is Off, so Flim users still get the hidden message.

**The question** appears when the summary is ready, not when the voice message is sent. It comes if the setting is Ask, someone in the chat is not known to use Flim, and the summary is ready within the 1 minute limit.

- It shows the summary itself: "Send this summary too? People without Flim get it as a reply to your voice message." Choices: "Send summaries" and "Don't send".
- **"Send summaries"** sends this summary and turns the setting On.
- **"Don't send"** turns the setting Off.
- **No answer within the minute, or the question is closed:** the question goes away, nothing is sent, and the setting stays Ask. The question comes again with the next voice message where it applies, until the user has chosen.
- **It disappears by itself** if everyone in the chat turns out to use Flim while it is showing. Their apps tell this automatically when the voice message reaches them (decision 021), which is why asking right away would often be wrong.

Whether someone is known to use Flim is checked when the summary is sent, not when the voice message is recorded.

- **"Share summary"** in the message menu sends the visible reply for one of the user's own voice messages. It is offered when there is a result and no visible reply has been sent.

### Receiving

Flim makes a brief by itself only for **new** voice messages:

- those that arrive while Flim is open
- those that have arrived since Flim was last open, when it is opened. It does not matter whether they are fetched now or were fetched in the background.

They must also have been sent within the last **month**. Voice messages that were already in Flim before are left alone, also when a transcription method is set up later. Opening a chat or scrolling back starts nothing.

- **Not marked:** start at once.
- **Marked "brief expected":** wait for the sender's version until 1 minute after sending. If it comes, use it. If not, or if "No brief" comes, start.

The minute is counted from when Signal's server received the voice message, so a wrong clock on either phone does not matter.

The first result to be ready is kept. A later one is thrown away. Nothing made by a recipient is sent to anyone.

When several are missing:

- The newest is done first, and one at a time.
- If the service cannot be reached or the allowance is used up, Flim stops, and continues with the same messages the next time it is opened.
- If one fails for another reason, it is not tried again by itself.

**"Make a summary"** in the message menu makes a brief for any voice message that has none: an older one, one that failed, or one of the user's own. The result stays on this phone.

No brief is made for message requests until they are accepted. The notification extension never makes one (decision 002).

If the user sent the voice message from another of their devices, Flim treats it as received: it may make a brief, but does not share it.

### Which briefs are believed

A brief is attached to a voice message only if it comes from the **same person** who sent that voice message, in the same chat. Anything else is ignored, and a visible reply then shows as an ordinary message.

### What the transcription method gets

Every attempt gets the audio and the **chat context**, so the method can place what was said:

- the message being replied to, if any, marked as such
- the five messages before the voice message, oldest first

Context is text only:

| Message                                  | What is included                          |
| ---------------------------------------- | ----------------------------------------- |
| Text                                     | The text                                  |
| Voice message with a result              | Its title, summary and transcript         |
| Voice message without one                | "Voice message"                           |
| Photo, video, file, location and so on   | Its kind, and its caption if there is one |
| Deleted or not available                 | "Not available"                           |
| View once, or a message Flim cannot show | Its kind only                             |

Each item has the sender's name. Media itself is never included.

The method gives back a title, a summary and a transcript, or one of the failures below. An attempt can be cancelled. All three methods follow the same contract, so nothing here depends on which one is in use.

### When it fails

The same place shows one short line, sometimes a second with more detail, and one action. No codes.

| Failure           | Text                                                                                           | Action                |
| ----------------- | ---------------------------------------------------------------------------------------------- | --------------------- |
| General           | Couldn't make a transcript.                                                                    | Try again             |
| No method in use  | Transcription isn't set up.                                                                    | Set up (decision 024) |
| No answer         | Couldn't reach the transcription service.                                                      | Try again             |
| Service fault     | The transcription service failed.                                                              | Try again             |
| Allowance used up | Own server: says that the key's allowance is used up.                                          | Try again             |
| Too many requests | Too many requests. Try again shortly.                                                          | Try again             |
| Sign-in refused   | Own server: sign-in was refused. Flim: the invitation code was refused.                        | Try again             |
| Wrong settings    | The transcription settings look wrong.                                                         | Try again             |
| Unusable answer   | The transcription service replied in an unexpected way.                                        | Try again             |

- The transcript and the summary are one attempt. If either fails, there is no result.
- Others never see a failure. Their own apps make a summary instead, if they have a method in use.

### Leaving and returning

- Leaving the chat or the app does not cancel the work. It continues as long as the phone allows.
- **Received:** work that had started is continued at the next opening.
- **Sent:** continued at the next opening too, but shared by itself only within the 1 minute limit. After that it is for the user alone, as is the result of "Try again". "Share summary" still sends it by hand.

### Removing

- Deleting a voice message for everyone also deletes the visible reply for everyone, as far as Signal's limits allow, and all Flim users' apps drop the brief.
- The visible reply and the hidden message carry the chat's timer. A brief never outlives its voice message.

### Size

A transcript that makes the Flim data larger than decision 021 allows is shortened from the end, with "…". The sender keeps the full text.

## Platform notes

- Core: owns the rules, timing, limits and sharing. Character limits count what the reader sees as one character, so an emoji is one.
- A fake method with fixed sample text exists for tests and previews only, and is never part of a release.

## Open issues

_(none)_

## History

- 2026-12-13: first write
- 2026-12-13: sharing by itself ends 1 minute after sending, and recipients wait that long; added "No brief"; notifications wait for the title (decision 020)
- 2026-12-13: the question about visible summaries comes with the ready summary, and again until answered; nothing visible is sent before that
- 2026-12-13: new voice messages up to a month old get summaries when Flim opens, others on request; texts are cut at 40 and 170 characters, also in the visible reply
- 2026-12-16: allowance used up applies only to a custom server; Flim has no plans (decision 027)
- 2026-12-16: a refused Flim invitation code is not described as sign-in
