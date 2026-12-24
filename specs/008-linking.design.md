---
decision: 008
slug: linking
created: 2026-12-13
---

# 008 — Linking to a Signal account (design)

Companion to [`008-linking.md`](008-linking.md). **Replay-canonical** with that decision.

## Context

Most users have Signal and Flim on the same phone. A phone cannot scan its own screen, and while the user is in Signal, iOS may suspend Flim and drop its connection. So another screen has to show the code, and something other than Flim has to hold the connection.

Boards: S01, S02, S03. The two same-phone steps have no board yet.

## Product design

### Steps

1. **Welcome (S01).** What Flim is, that it is independent of Signal, and one action: "Link to my Signal account".
2. **Where is Signal?** "Is Signal on this phone?" with two choices: "On this phone" and "On another phone".
3. **Name (S03).** Prefilled "Flim on iPhone" or "Flim on Android". It comes before the code, so that nothing waits for the user once Signal has answered.
4. **The code.** One of the two paths below.
5. Notifications (decision 022), then transcription (decision 024), then the chat list.

There is no syncing screen. The user never waits for sync: it carries on in the background, and the chat list shows it (decision 010).

Before the code is shown, the screen says: new messages arrive from now on, and older ones stay in Signal.

### Signal on another phone (S02)

- Flim holds the connection and shows the code itself.
- A new code appears every 45 seconds, with a countdown. The previous one still works until its connection closes.
- After five codes, the screen stops and offers "Show a new code".
- Flim moves on by itself once the code has been scanned. The board's "I scanned it" button is not needed.

### Signal on this phone

1. Flim says: "Open **flim.me/link** on a computer or another screen", with a "Scan code" button.
2. The page shows a **pairing code**. The user scans it with Flim.
3. The page switches to the **Signal code**, renewed every 45 seconds. Flim shows three steps: open Signal, go to Settings › Linked devices › Link new device, scan the code on the other screen.
4. The user scans it with Signal and confirms there.
5. The page says "Done. Go back to Flim."
6. Back in Flim, linking finishes by itself.

The page carries this text throughout: "This links Flim to your Signal account. Only continue if you started this in Flim on your own phone."

### How the pieces talk

| Piece | Knows | Does not know |
|---|---|---|
| Flim | Its private linking key | |
| Page | A random secret it made, and Flim's public key | Flim's private key |
| Helper | A session number, the linking address from Signal, Signal's encrypted reply | The page's secret, either key |

1. The page opens a session with the helper and makes a random secret in the browser. The pairing code holds the session number and the secret.
2. Flim scans it, makes its linking key pair, and sends the page its public key through the helper, encrypted and authenticated with the secret. The helper cannot read or swap it. Flim also sets a pick-up token for later.
3. The helper opens a linking connection to Signal and passes the address to the page. It opens a new one every 45 seconds, and keeps the previous one until it closes.
4. The page builds the Signal code from the address and Flim's public key.
5. Signal's encrypted reply arrives at the helper. It is kept in memory until Flim picks it up with its token, then erased. If Flim has not picked it up within 4 minutes, it is erased anyway, because Signal stops accepting a reply after about 5 minutes.
6. Flim decrypts the reply with its private key, registers itself as a linked device directly with Signal, and the helper is no longer involved.
7. If the reply is gone, or Signal refuses it as too old, Flim says that linking took too long and offers "Link again", which starts a new session with a new code. The core reports both as one reason, "link expired".

### Limits on the helper

- Sessions exist only in memory, and end after 10 minutes, or as soon as the reply is picked up, or 4 minutes after the reply arrives. Whichever comes first.
- One Flim and one reply per session.
- Requests are limited per source address, in memory only.
- It connects only to Signal's linking address and checks Signal's own certificate.
- It logs nothing about sessions (decision 007).

### The page

- Static and self-contained: no third-party scripts, no analytics, no cookies, and a content security policy that allows connections only to the helper.
- The QR code drawing library is bundled.
- Works in any current browser, on a computer, tablet or phone.

### Reading the account's storage

Contacts, groups and each chat's settings come from Signal's storage service, the account's encrypted state on Signal's servers. Flim reads it and never writes it (decision 032). The old contact-sync request is not used.

- **Key:** derived from the account entropy pool that the linking reply carries. If there is none, Flim asks the main device for its keys.
- **What is read:** contact records, group records and the account record. A group v1 record and everything else is ignored.
- **Contacts:** names in the order of decision 010. New chat lists those who are not hidden, blocked or unregistered, and who are in the address book or share profiles with the user.
- **Groups:** every group that the user shares their profile with and has not blocked is listed, also without messages, with its members as the preview. Its name and members are then fetched from Signal's group service. A group that no longer has the user as a member is not listed.
- **Chat settings:** pinned chats and their order, muted until, archived and marked unread, also for Note to Self. Message requests already accepted are accepted.
- **When:** after linking, and when the main device says the storage changed. Not in the notification extension. A failed read is tried again.
- **Sync is pending** from linking until the storage has been read and the groups fetched once. It is **taking long** after 30 seconds without progress (decision 010).

### When something goes wrong

| Situation | What happens |
|---|---|
| Session too old, or the helper restarted | Both Flim and the page say so, with "Start again" |
| The helper cannot be reached | Flim says linking on the same phone is not available right now, and offers the other path |
| The account already has the most linked devices Signal allows | Flim says to remove one in Signal |
| The user closes the page after Signal confirmed | Nothing: Flim can still finish |

### After linking

- Flim starts receiving as soon as the link is finished.
- Contacts, groups, pins, mutes and the account's settings for read receipts, typing indicators and link previews come from Signal's sync (decision 019).
- Flim does not offer Signal a history transfer, so Signal does not ask the user about one.

## Platform notes

- Server: `servers/link-helper/`, at `link.flim.me`, deployed by decision 007.
- Site: the page is part of `website/`, at `flim.me/link`.
- iOS and Android: scanning the pairing code needs camera permission, asked for only on this path.

## Open issues

_(none)_

## History

- 2026-12-13: first write
- 2026-12-13: named all the settings that come from the account
- 2026-12-13: the device is named before the code is shown
- 2026-12-24: removed the blocking syncing screen (S04); sync shows in the chat list (010). Edited in place at the project owner's instruction, although implementation had started
