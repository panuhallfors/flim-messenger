---
decision: 020
slug: local-notifications
created: 2026-12-13
---

# 020 — Background refresh and notifications (design)

Companion to [`020-local-notifications.md`](020-local-notifications.md). **Replay-canonical** with that decision.

## Context

Signal wakes only its official apps. Without the doorbell, Flim can fetch only when it is open or when the phone gives it time in the background. On iOS that depends on how often the user opens the app, and may be hours apart or not happen at all.

## Product design

### When Flim fetches

- **Open:** connected all the time.
- **Returning to Flim:** fetches at once.
- **In the background:** a refresh requested **15 minutes** ahead, each time Flim leaves the screen and after each refresh. The phone decides when it really runs, which can be much later. A shorter time is not possible on Android, and a longer one would only rule out earlier chances.
- **Doorbell:** decision 022.

Each fetch empties the queue as far as time allows. Only one fetch runs at a time (decision 002).

### What is notified

| Event | Notifies |
|---|---|
| New message | Yes. A voice message that is getting a title may wait for it, see below. |
| Message request | Yes, without its text |
| Reaction to the user's own message | If turned on (decision 019), when Flim next fetches. There is no doorbell for it (decision 022). |
| Missed call | Yes, once (decision 018) |
| Someone's summary of their own voice message | No separate one (decision 023) |
| Edit, deletion, group change, hidden Flim data | No |
| Message in a muted chat | No. A mention follows the user's Signal setting for that chat. |
| Message older than a day when first fetched | Counted as unread, no alert |

### Voice messages waiting for a title

This applies to voice messages marked "brief expected" (decision 021): sent from Flim, with a summary on its way.

- **The title is there:** notify at once, with the title.
- **No title yet:** wait for it for up to **20 seconds**, counted from the doorbell, or from fetching the message if there was none. If it comes, notify with the title. If not, notify as an ordinary voice message.
- **Do not wait** if more than 1 minute has passed since sending, or if the sender's app has said that no summary is coming (decision 023).

While waiting:

- The message itself shows in the chat and the chat list at once.
- Other messages are notified at once. They neither wait nor end the wait.
- If the message is read, deleted or expires, the wait ends without a notification where the phone allows it (decision 022).

If the title comes after the notification, the notification is updated without a new sound the next time Flim runs. If the title is empty, the notification says "Voice message". The quiet banner inside Flim follows the same rules.

Other voice messages are notified at once: those from official Signal apps, and those from Flim without the mark, because the sender has no transcription method in use and no title is coming.

### How it looks

- Sender's name, the group's name if there is one, and the text. Voice messages show a microphone and the title, or "Voice message" without one. The summary and transcript are never in a notification.
- Grouped by chat.
- Previews follow the phone's own setting. With previews hidden, only "New message" is shown.
- The badge on the icon counts unread messages in chats that are not muted.
- A notification is updated or removed when its message is edited, deleted, expires or is read elsewhere.

### The chat that is open

Messages in it do not notify. Messages in other chats show a quiet banner inside Flim.

## Platform notes

- Waiting for a title: on iOS after a doorbell, the extension waits. It gets about 30 seconds in all, so 20 leaves room for fetching and showing. In a background refresh and on Android, a notification without the title is scheduled for the 20 second mark, and replaced if the title comes first. 
- **One connection:** Signal allows one connection per device and closes the older one. Whoever waits therefore keeps the lock on fetching (decision 002) and the connection, and goes on receiving. Messages that arrive meanwhile are notified at once, also when another doorbell comes for them. If the user opens Flim, the wait ends and the app takes over.
- iOS: `BGAppRefreshTask`, with the 15 minutes as its earliest start. Request the next one at the start of each run, so that a run cut short does not break the chain. Low Power Mode or turning off background refresh stops it.
- Android: periodic `WorkManager` work, at least 15 minutes apart, with notification channels per type.

## Open issues

_(none)_

## History

- 2026-12-13: first write
- 2026-12-13: voice messages marked "brief expected" wait up to 20 seconds for their title
- 2026-12-13: background refresh is requested 15 minutes ahead
- 2026-12-13: waiting for a title keeps the connection and the lock; reactions do not ring
