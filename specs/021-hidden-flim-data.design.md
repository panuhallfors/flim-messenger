---
decision: 021
slug: hidden-flim-data
created: 2026-12-13
---

# 021 — Hidden Flim data and knowing who uses Flim (design)

Companion to [`021-hidden-flim-data.md`](021-hidden-flim-data.md). **Replay-canonical** with that decision.

## Context

The doorbell needs to hand out tokens, and the voice brief needs to reach other Flim users. Both need to know who uses Flim. One mechanism serves all three.

## Product design

### The field

- One extra field, **Flim data**, in Signal's ordinary data message. Its number is far outside the range Signal uses, so the two do not collide.
- It is encrypted together with the rest of the message. Signal's servers and Flim's servers cannot see it.
- It has one version number, for the format of the whole field. See "Changing the format".

| Part           | Meaning                                                    | Used by       |
| -------------- | ---------------------------------------------------------- | ------------- |
| Format version | Always present. Its presence alone means "sent from Flim". | This decision |
| Doorbell token | How to wake this person for this chat                      | 022           |
| Brief expected | On a voice message: a summary from the sender may follow   | 023           |
| No brief       | The summary of one voice message is not coming after all   | 023           |
| Brief          | Title, summary and transcript of one voice message         | 023           |

### Changing the format

People update at different times, so old and new versions of Flim must understand each other.

- **A higher format version is never a reason to ignore the field.** Flim uses the parts it knows and skips the rest.
- **Adding:** new parts, and new details in existing parts, can be added at any time. Older apps skip them.
- **Changing:** an existing part never changes its meaning, and its field number is never reused. If it has to work differently, it becomes a new part with a new number, and the format version goes up.
- **For 6 months** after the release that brings the new part, Flim sends the old part as well. Newer apps use the new one when both are there. After that the old one is no longer sent or read.
- A long text is not sent twice. During those 6 months the transcript stays in the old part only, and newer apps read it from there, so the size limit below holds.
- Every such change is a new decision. It describes the new part and gives the date when the old one ends.

The format version says nothing more than which format is used. Flim's own version number is never sent to other people.

### Two ways to send it

1. **On a visible message.** Every message the user sends from Flim carries the field.
2. **As a hidden message** that has nothing to display.

A hidden message always repeats the chat's current disappearing-message timer and, in groups, the group's identity, so that no app reads it as a change. It is marked as not urgent, so Signal does not wake phones for it. Flim never shows it, counts it as unread or notifies about it.

### Knowing who uses Flim

- When a message with the field arrives, Flim remembers that person and the time.
- A person counts as a Flim user for **90 days** after the latest one.
- In a group, everyone is known to use Flim only if every other member is.
- A doorbell token from someone is therefore also proof that they use Flim, but a person without a token may still use it, for example on an Android phone without Google Play services.
- Nobody asks the relay. Asking would reveal who has muted a chat, and tell the relay when someone is about to write.

### Answering automatically

Flim sends one hidden message back, with its own field and token, when a message with the field arrives and either

- it is the first one from that person, or
- this Flim has sent nothing with the field in that chat for **60 days**.

The second rule keeps someone who only reads from being forgotten after 90 days. This way both sides are ready after one message.

- Only in chats the user has accepted. Never to message requests or blocked people.
- In a group, one answer covers everyone. It is sent after a random wait of up to a few minutes, and skipped if the user has written there in the meantime.
- An automatic answer is marked as such, and is never answered.

### The user's other devices

The user's own devices receive copies of what the others send. A second Flim uses them. Official apps drop the hidden ones.

### Size

Flim data is kept under **32 KiB**. Only a transcript can come near that, and it is shortened from the end (decision 023).

### Trust

Anyone can write their own client, so the content is treated like any input from that person: checked for size and shape, shown only as plain text, and believed only about the sender's own messages.

## Platform notes

- Core only. The field is added to Flim's copy of Signal's message definition, and the number is recorded there.

## Open issues

_(none)_

## History

- 2026-12-13: first write
- 2026-12-13: added "No brief"
- 2026-12-13: newer versions are read as far as they are known; old formats are sent for 6 months after a change
- 2026-12-13: Flim also answers when the user has sent nothing in the chat for 60 days
