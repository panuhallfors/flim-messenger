---
decision: 035
slug: listener
created: 2026-12-20
---

# 035 — One open connection while Flim is open (design)

Companion to [`035-listener.md`](035-listener.md). **Replay-canonical** with that decision.

## Context

Decision 020 had Flim connected "all the time" while open. Built as one fetch after another, each opening a connection, emptying the queue, lingering and closing, it cost battery and left gaps. The pieces for one long connection already exist: the websocket with its own 30-second keepalive, storing each envelope before acknowledging it (002), and the single fetch lock.

## Product design

### The connection

- The core opens the authenticated connection and keeps it. The library sends a keepalive every 30 seconds and closes the connection if one is not answered.
- Each envelope is stored in one transaction and only then acknowledged, exactly as when fetching (002).
- Registration (decision 003) is renewed at the start and then every 24 hours. If that fails, receiving goes on, and the next connection tries again.

### Upkeep

What follows fetching (contacts and groups that messages say changed, the doorbell, what is due to be sent, reads to tell) runs 2 seconds after the last envelope, and every 60 seconds when nothing arrives, which also removes what has expired (009). The app is told after each.

### Telling the app

The core tells the app: **changed** (after each new message and each upkeep), **connection** up or down, and **ended** with a reason. Never any content; the app reads what it needs from the core, as it does after a fetch. The app then does what it did after a fetch: files fetched without asking (011), screens, notifications (020) and the badge.

### Losing the connection

- Waits 1, 2, 4 ... 60 seconds between tries, and starts again from 1 second once connected.
- Ends, and does not retry, when Signal says the device is unknown (009: remembered as unlinked) or the version is no longer accepted. Anything else is tried again.

### Stopping

- Stopping stores and acknowledges what has arrived, closes the connection and lets go of the fetch lock, in a few seconds at most. Letting go of the listener does the same.
- The app listens while on the screen and stops when it is not. The background refresh and the doorbell (020, 022) are as before.

### The fetch lock

- Listening holds the lock (002), so the notification extension and a background refresh cannot fetch at the same time. They are told `Busy`.
- The extension then reads the database: the app has the message, or has it within moments. It looks for up to 20 seconds, and shows what the core says is due. If nothing is due in time, the doorbell's generic notification stays, as when no fetch worked (022).
- The app starting to listen while another process fetches is told `Busy` and tries again in 5 seconds.

### Sending while listening

Sending opens its own connection (it does not use the listening one), and Signal ends the older connection when a new one opens. The listener notices, waits 1 second and connects again. Messages that arrived in between were not acknowledged and come again; they are recognised and stored once.

## Platform notes

- Core: `receive::listen` shares the per-envelope step and the upkeep with `fetch`. `Core::listen` runs it on a thread of its own and returns a `Listener`, which has `stop`. The observer is a callback interface.
- iOS: `RefreshModel.stayConnected` listens, and the root view starts it when the scene is active and cancels it otherwise, waiting for the earlier one to let go before the next starts.

## Open issues

_(none)_
