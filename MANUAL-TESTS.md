# Manual tests

Checks that need a person, a real phone or a second account. Each one tests an assumption listed under **Prove early** in a decision. Do them in the order given. Write the result in the decision's Verification section, with the date, and tell Claude, who records it.

**If a check fails, stop and discuss.** Do not work around it.

For now there is one iPhone and one Signal account (also linked to Desktop). The checks that need more are in "Later".

## What you need for parts A to D

| Need                                          | Notes                                                                                                                                                                                |
| --------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| Paid Apple Developer account                  | For push, the Ad Hoc export and the identifiers. Put the team id in `ios/Local.xcconfig`.                                                                                            |
| Mac with Xcode, and a cable to the iPhone     | The iPhone is registered in the team and has Developer Mode on.                                                                                                                      |
| An APNs key                                   | Made in the developer portal (Keys, Apple Push Notifications service). Keep the `.p8` file in `.secrets/`. Claude never opens it, so you run `send-push.swift` yourself.             |
| The iPhone with the Signal account            | Use a test account, never a personal one. Signal allows five linked devices. Desktop and the CLI's "Flim test" already use two. Unlink "Flim test" with `cli unlink` if you run out. |
| The same iPhone must not hold a personal Flim | Decision 005.                                                                                                                                                                        |

**Never upload anything to Apple** (decision 030's lock is closed). In Xcode, choose **Export**, never **Upload**.

### Linking the app on the phone that holds Signal

A phone cannot scan its own screen, so the app links through the link helper (decision 008), as Flim will for everyone with Signal on the same phone. The real `/link` page, the pairing code and the hosted helper do not exist yet. For the test, the helper runs on a throwaway server, and the proof app stands in for the page: it shows the code as text, and you carry it to the Mac.

Once, on the Mac: `brew install qrencode`.

1. Make a small server at UpCloud (Debian or Ubuntu, the smallest size; the same kind as for `check-signal.sh`). On it, as root, install the build tools once:

   ```sh
    apt-get update && apt-get install -y build-essential cmake curl
   ```

   Then, from the repository on the Mac, as a normal account on that server:

   ```sh
    servers/link-helper/run-temporary.sh USER@SERVER
   ```

   It copies the helper into that account's home, builds it (a few minutes) and starts it. It prints the address to type into the app. If the phone cannot reach it, open port 8787 in the server's firewall.

2. In the app, under **Signal is on this phone**, type that address and tap **Link through a link helper**.
3. The app shows the code as text. Tap **Copy code**. On the Mac, with Handoff on (Universal Clipboard), run:

   ```sh
    pbpaste | qrencode -t ANSIUTF8
   ```

   A QR code appears in the terminal. The code changes every 45 seconds. Copy again if it has expired.

4. On the iPhone, open Signal, Settings, Linked Devices, Link New Device, and scan the QR code on the Mac screen. Confirm in Signal.
5. Go back to Flim. It finishes the link by itself. Signal's reply waits at the helper, and it must be picked up within about 4 minutes.

If the app says the link took too long, start again from step 2.

**Delete the server when you are done with the checks.** It holds no keys or accounts, but it has no TLS and nobody should find it.

This also tries the helper client inside an iOS app, which has not been done yet. If step 2 fails at once, the problem is the connection or the TLS setup, so tell Claude the error.

## A. The core links into an iOS app (decision 002)

Assumption: the core and its encrypted database build into an iOS app, with no OpenSSL clash. (The Android half is later.)

1. `brew install xcodegen protobuf cmake`, then in `ios/`:
   ```sh
    cp Local.xcconfig.example Local.xcconfig     # once; edit in the team id
    scripts/build-core.sh
    xcodegen generate
    open Flim.xcodeproj
   ```
2. Pick the iPhone and press Run.
3. Link the app as described above. Allow notifications when asked.
4. Tap **Fetch messages**. Send yourself a message from Desktop first, so there is one.
5. Type a reply and tap **Send**. It should arrive on Desktop and in Signal on the phone.

**Pass:** it builds, links, fetches and sends. **Fail:** a build or link error. Copy the error text to Claude. The Swift was only parsed and type-checked in the container, so the first errors are expected.

## B. Extension memory under 20 MB (decisions 002, 022)

Assumption: the notification extension fetches and shows the real message inside iOS's memory limit. If it does not, decisions 020 and 022 break (they promise the real sender and text).

Set up:

1. Run the app from Xcode once, then **stop it and start it again from the home screen**. A debugger changes the limits.
2. With the app open, long-press the **Push token** (a long string of letters and digits) and copy it. It is the address Apple uses to reach this app on this phone, and `send-push.swift` needs it to send the test push. It is private: do not paste it into the chat, a commit or a file in the repo. Paste it only into the command below. With Handoff on, a copy on the phone pastes on the Mac.
3. **Then** force-quit the app (swipe it away). The push must start the extension, not the app. A swiped-away app still gets its notification extension run for a visible push like this one.
4. Which Apple push service the token belongs to depends on how the app was installed. A build run from Xcode uses the **sandbox** service, so add `--sandbox` to the command. A Release Testing build (part D) uses the production service, so leave `--sandbox` out, and use the token that build shows (it is a different one).

Push command, in a terminal on the Mac (you run it, Claude does not):

```sh
swift ios/scripts/send-push.swift .secrets/KEY.p8 KEY_ID TEAM_ID DEVICE_TOKEN --sandbox
```

It should answer `200`.

Cases, one at a time. Open the app after each and read **Measurements**. The line is `push: N envelopes, M new, queue emptied …, ran S s, peak P MB`.

| Case         | How                                                                                                                                                             |
| ------------ | --------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| One message  | From Desktop, send one message to Note to Self. Then send the push.                                                                                             |
| A long queue | With the app force-quit, send 50 short messages to Note to Self (in the container: `for i in $(seq 50); do cli send self "test $i"; done`). Then send the push. |

**Pass:** `peak` under 20 MB in both. **Fail:** over 20 MB, or no `push:` line at all and the notification says only "New message" (iOS killed the extension). Send Claude the lines. They hold numbers only, no message content.

A large group is the third case in decision 002, and it is in "Later".

## C. A push starts the extension and it stays connected for 20 seconds (decision 022)

Assumption: after the queue is empty, the extension can keep its connection to Signal for 20 seconds, and a message that arrives in that time is received.

1. App force-quit, nothing waiting in the queue.
2. Send one message to Note to Self from Desktop.
3. Send the push.
4. Note the time. About **8 seconds** later, send a second message to Note to Self from Desktop.
5. Wait. The notification should appear about 20 to 25 seconds after the push.
6. Open the app and read **Measurements**.

**Pass:** the line says `2 new` (or the second message appears in the list), `ran` is at least 20 s, and the notification shows real text. **Fail:** `1 new`, a `ran` far below 20 s, no `push:` line, or the notification shows only "New message". The result says whether 20 seconds is available: if not, decisions 022 and 023 need a shorter wait.

Do C with the development build (`--sandbox`) first, and once more with the Release Testing build from D (no `--sandbox`, and the token from the Release Testing build).

## D. Another signature keeps the data (decision 030)

Assumption: a build with another signature but the same identifier, installed over the first, keeps the database, keys and link to Signal.

1. With the development build linked and holding at least one message (parts A to C), in Xcode choose Product, Archive.
2. In the Organizer, Distribute App, **Release Testing** (called Ad Hoc in older Xcode; if it is not listed, choose **Custom** and pick it on the next screen), then **Export** (never Upload). Do not choose Debugging: it uses the same signature as the build you ran from Xcode. Xcode writes a folder that holds `Flim.ipa`.
3. Connect the iPhone with the cable and unlock it. In Xcode, open Window, Devices and Simulators (Shift-Cmd-2), select **Devices**, click the iPhone, and under **Installed Apps** click the **+** and choose `Flim.ipa`. Or in a terminal: `xcrun devicectl device install app --device DEVICE_ID path/to/Flim.ipa` (`xcrun devicectl list devices` shows the id). **Do not delete the old app first**: the data must still be there.
4. Open the app. Do **not** link again.

**Pass:** the app is still linked, the messages are still listed, and **Fetch messages** and **Send** work. **Fail:** the app asks to link, or the messages are gone. That is the case 030's release plan depends on.

Then repeat part C with this build.

## When done

- Unlink the app (**Unlink this device**), unless you keep using it.
- Tell Claude the results, with the `push:` lines. Claude records them in decisions 002, 022 and 030, and updates this file.

## Later

Not possible with one account and one phone. Do these when you have a second test account, an Android phone or a larger group.

| Check                                                                                                          | Decision | Needs                                                                               |
| -------------------------------------------------------------------------------------------------------------- | -------- | ----------------------------------------------------------------------------------- |
| Accept, block and unblock reach Signal: the other person is not told, and sees what an official app would show | 015      | A second account. `cli accept`, `cli block`, `cli unblock` already exist.           |
| Hidden messages show nothing in Signal for Android                                                             | 021      | An Android phone linked to the same account.                                        |
| A hidden message from another person's account shows nothing                                                   | 021      | A second account. `cli hidden` sends one.                                           |
| Extension memory with a large group                                                                            | 002      | The real app, later (the user's decision, 2026-12-19). A group with many members.   |
| A linking reply that waits close to 5 minutes, on the real linking screen                                      | 008      | The real app, later. The server and core are tested already.                        |
| Smooth animation and gestures                                                                                  | 011      | The real app.                                                                       |
| End of a group call                                                                                            | 018      | Two accounts.                                                                       |
| Look of the shared reply                                                                                       | 023      | The real app.                                                                       |
| One week of background measurements                                                                            | 020      | A usable build. Start as soon as there is one.                                      |
| Replies, reactions, edits, deletions and a changed timer sent from Flim look right in Signal on a phone, and the other way round | 012 | A second account and the real app, or `cli`. |
| The safety number in Flim equals the one in Signal for the same person, and a scanned code matches | 015 | A second account. Flim makes it with fingerprint version 2 and the 16 bytes of each account identifier. |
| A link preview is made for a real page, and the page sees only an address and nothing else | 012 | The real app, a page you control with an access log. |
