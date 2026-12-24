---
decision: 022
slug: doorbell
created: 2026-12-13
---

# 022 — Doorbell notifications and push relay (design)

Companion to [`022-doorbell.md`](022-doorbell.md). **Replay-canonical** with that decision.

## Context

Flim's linked device has its own queue on Signal's servers. The only thing missing is something to wake the phone. Board: S04b.

## Product design

### Roles

- **Relay:** stores each device's push address and the hashes of its doorbell tokens. It never connects to Signal.
- **App:** both sender and recipient. Signal keys and tokens stay here.

### Registering a device

1. On first run, the app registers its push address and gets a random **credential**. It sends nothing that says who the user is. On iOS it also says which of Apple's two push services the address belongs to: the test one for builds run from Xcode, the real one for all others. The relay sends each push to the right one.
2. The credential is used to add and remove tokens, and to update the push address when it changes.
3. If the relay no longer knows the credential, for example after its database was lost, the app registers again with the same tokens.

### Removing a registration

- **Unlinked in Flim or from elsewhere:** Flim removes its registration (decision 009).
- **Push address no longer valid:** when Apple or Google says so, for example after Flim has been deleted from the phone, the relay erases the registration and its tokens.

### Tokens

- Random, one per chat, made by the **recipient**. In a direct chat it stands for that contact. In a group, all members share one, so the relay cannot tell which of them rang.
- The recipient registers the token's hash with the relay, and sends the token to the others as Flim data (decision 021).
- A token lasts until the recipient removes it.
- **Mute** (set in Signal, followed by Flim): the token is removed at the relay, and the rings are dropped silently. With a time limit, it is registered with a start time, so it begins to work again by itself. **Unmute:** the same token is registered again.
- **Block, leave a group, decline a request:** the token is removed and thrown away.

### Ringing

1. The message is sent through Signal.
2. Only when Signal has accepted it, the app sends the token to the relay. Nothing else goes with it.
3. In a group, it rings once for each member whose token it has.
4. It rings only for **new messages**: text, voice, photos, videos, files, contacts, locations and polls. Never for anything else, such as reactions, edits, deletions, votes, timer and group changes, receipts, typing or hidden messages. Many of these show no notification, and on iOS a ring would then show an empty one.
5. Without a token there is no ring, and decision 020 applies.

Voice messages ring at once like any other message. Their title and summary do not ring when they follow, whether they are hidden or a visible reply (decision 023): Signal's server delivers them to a phone that is waiting, and others get them at the next fetch. A second ring could alert twice for one message, because iOS shows something for every push.

### What the relay does

- Looks up the token. If it is unknown, removed or not yet active, nothing happens, and the sender gets the same answer either way.
- Limits how often a token or source can ring, in memory only.
- Sends the push: on iOS a visible one with a generic text that the app may replace, on Android an urgent one without content.
- Sends nothing on its own initiative.

### What the relay keeps

- Only the present state: registrations, push addresses and their push service, hashed tokens and start times.
- No record of rings: no log, times or source addresses. Removed items are erased at once. Only totals for the whole service are counted.

### Receiving

1. The push starts the notification extension (iOS) or the message handler (Android).
2. It fetches and decrypts in notification mode (decision 002) and shows the messages as decision 020 describes.
3. A voice message that is getting a title waits for it for up to 20 seconds, while the same connection goes on receiving other messages, and is then shown with or without it (decision 020). The same on iOS and Android.
4. If nothing new is found, time runs out (about 30 seconds on iOS) or the phone has not been unlocked since a restart, iOS shows the generic text "New message". The app completes the fetch later. Android shows nothing.

On iOS the generic text can therefore also appear for a message that was already read elsewhere, a chat that was just muted in Signal, or a blocked person writing in a group. That is accepted. Apple has a special permission that avoids it (decision 033).

### Telling the user (S04b)

Shown once after linking, before the phone's own permission question. The title is "About notifications", followed by: Flim isn't the official Signal app, so notifications work a little differently.

**When messages arrive**

- From people who use Flim: right away.
- From people who use Signal: sometimes late, and always there when Flim is opened.

**Good to know**

- Private: notifications go through Flim's own service. It never sees what is written, the user's number or their contacts.
- Signal on this phone too? The user may be notified twice. Notifications can be turned off in either app; with Signal's off, some messages arrive later.

Two actions: "Turn on notifications" and "Not now". If notifications are not turned on, or permission is refused, everything else still works.

### What others can learn

| Who                    | What                                                                                                                                                 |
| ---------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------- |
| Relay, stored data     | Push addresses, and how many chats each device can be rung for                                                                                       |
| Relay, if watched live | When a token is rung and from which network address. Because tokens do not change, a pair's activity could be followed without knowing who they are. |
| Apple, Google          | That a phone received a push, and when                                                                                                               |
| Contacts               | That the user runs Flim. Not whether they are muted.                                                                                                 |

## Platform notes

- Server: `servers/relay/`, at `push.flim.me`, deployed by decision 007.
- iOS: notification service extension and app group. Ad hoc builds use Apple's production push service (decision 004), and builds run from Xcode its sandbox. The same APNs key works for both. The app reads its own signing to know which one it uses.
- Android: an urgent FCM data message. Google Play's data safety form must mention the push address and the relay.

## Open issues

_(none)_

## History

- 2026-12-13: first write
- 2026-12-13: titles and summaries do not ring; the receiving side waits up to 20 seconds for a title
- 2026-12-13: rings only for new messages; mutes come from Signal; registrations are removed when unlinked or no longer valid
- 2026-12-13: the relay supports both of Apple's push services
- 2026-12-24: new layout and wording for telling the user (S04b), edited in place although built; no longer says that Signal still notifies when Flim's notifications are off
