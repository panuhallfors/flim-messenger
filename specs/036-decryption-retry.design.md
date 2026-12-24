---
decision: 036
slug: decryption-retry
created: 2026-12-24
---

# 036 — Asking for an unreadable message to be sent again (design)

Companion to `036-decryption-retry.md`. **Replay-canonical** with that decision.

## Context

- Decision 013 names the line "A message couldn't be read" and says it comes after Signal's attempt to have the message sent again.
- In Signal the receiver sends a *decryption error message* to the sender. It names the failed message by its time and the device that sent it. For a one-to-one message it also holds the ratchet key taken from the failed ciphertext, so the sender can see which session failed. The sender's device then sends the content again on a fresh session.
- A one-to-one request is sent as plaintext content, because the session it repairs cannot be used. A group's sender-key failure goes through the ordinary encrypted session.

## Product design

**What is kept of a failure.** When an envelope from a person cannot be decrypted, the core keeps its sender, device, time and kind (one-to-one or sender key) and, for one-to-one, the data the ratchet key is read from. It keeps no content, since there is none it can read.

**Duplicates first.** Before anything is sent, the core checks that no message from that sender with that time is stored and that no request for it is recorded. A duplicate delivery of a message that is already stored fails to decrypt too, and must be left alone.

**The request.** One request per failed message, sent only to its sender, through Signal, holding no content. It is recorded with its time. Nothing is logged but the kind of failure.

**Limit.** At most 5 requests to one sender in an hour. Beyond that the failures are counted and no request is sent, and the line below is still shown when its time comes.

**The line.** The failed message is stored as a line of its own kind in the place the message would have had, but is not shown for 10 minutes. If the sender's copy arrives meanwhile, the real message replaces the line and it never shows. After 10 minutes with no copy the line shows, in the chat list too as the last message if it is the newest. When the real message arrives later still, it replaces the line.

This needs the store to let a message replace a line with the same sender and time. Today a second message with the same sender and time is ignored.

**Groups.** A sender-key failure in a group asks the sender in the same way, using the library's existing function. The line is in the group's chat, from that sender.

**Sent from the notification extension.** The extension may find the failure first. It only records it. The core sends the request at its next fetch in the app, so that two processes do not ask twice.

## Platform notes

- iOS: the line is a quiet event line with a catalog text in English and Finnish. The core returns the kind and the app words it.
- Core: the one-to-one request is a new function in the vendored libsignal-service-rs as a separate patch, `libsignal-service-0006-decryption-error.patch`, that sends plaintext content over the existing fan-out.

## Open issues

- 10 minutes before the line shows, and 5 requests in an hour, are proposals. Signal's own apps decide these numbers in their code and they are not published.

## History

- 2026-12-24: first write
