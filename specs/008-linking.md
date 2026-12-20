---
id: 008
slug: linking
title: Linking to a Signal account
kind: product
status:
  core: implementing
  ios: built
  android: deferred
  server: built
  site: built
created: 2026-12-13
amends: []
---

# 008 — Linking to a Signal account

## Intent

The user links Flim to their Signal account with a QR code, also when Signal is on the same phone as Flim, and then sees their contacts and groups.

## Acceptance

- [ ] A user with Signal on another phone can link by scanning a code shown in Flim.
- [ ] A user with Signal on the same phone can link using a computer or any other screen with a browser, at their own pace.
- [ ] Switching between Flim and Signal during linking does not break it. If it does fail, the user can start again with one tap.
- [ ] The user names the device, and that name appears in Signal's list of linked devices.
- [ ] After linking, contacts, groups and pinned and muted chats appear. New messages arrive from then on.
- [ ] Nothing on `flim.me` or on Flim's servers can read the keys Signal sends to Flim.

## Non-goals

- Registering a new account.
- Importing message history from the phone. Chats start empty, and the user is told so before linking.
- Linking on one phone without a second screen. Signal only links by scanning with its camera.
- Several Signal accounts in one Flim.

## Notes

Read from Signal's public source on 2026-12-13:

- The server closes a linking connection after 90 seconds, and each connection has its own random address. If it drops, its code is dead and Signal's reply cannot be delivered.
- Signal's own apps show a new code every 45 seconds.
- Opening a `sgnl://linkdevice` address in Signal on iOS or Android only tells the user to go and scan the code.
- Signal's server uses its own certificate authority, so a web page cannot connect to it directly.

Design: [`008-linking.design.md`](008-linking.design.md)

## Verification

### Prove early

Check these on real devices or services as soon as the code allows, before building further on them.

- How long Flim can wait between Signal's reply and finishing the link. The helper's holding time must be shorter. Measured on 2026-12-16: 300 seconds works and 600 does not, so Signal's limit is about 5 minutes and the helper holds a reply for 4.
- Signal accepts linking connections that come from a server address.
- The full path on one iPhone: Flim, computer, Signal, back to Flim.

### core

- 2026-12-16, command-line tool and one iPhone account: linking directly worked. Linking through the helper worked with the link finished at once, 60 seconds and 300 seconds after Signal's reply. Finishing 600 seconds after Signal's reply failed (Signal answered "invalid device verification code"). The helper now holds a reply for 4 minutes (`d008_a_reply_is_let_go_after_the_hold`), and the core reports Signal's refusal as "link expired" (`d008_signal_refusing_an_old_reply_is_reported_as_link_expired`).

- 2026-12-20: after linking, the core asks the main device for the contacts and the block list (`request_contacts`, `request_list`); the contacts file is fetched and read after the fetch (`import_waiting`), and not inside the transaction that stores the message. Tests (`d010_contacts_from_the_main_device_give_the_chats_their_names`, `d010_a_contacts_file_that_is_cut_short_is_an_error_and_changes_nothing`) read a contacts file; downloading it from Signal's file server and answering from a real main device are not yet seen live.
- Tests (2026-12-20, pass): `d008_the_helper_client_gives_its_key_sealed_for_the_page_and_returns_the_reply` (the key is sealed with the pairing secret and bound to the session; the helper is not given the secret), `d008_a_session_the_helper_has_forgotten_is_reported_as_link_expired`, `d008_a_pairing_code_is_read_as_the_page_writes_it_and_others_are_refused`.
- Built: the pairing code, the sealed key, picking up the reply through the helper, finishing the link. The helper's session is now started by the page (the app no longer makes it), so the earlier form of the helper's interface is gone.
- Not in the core: groups and pinned and muted chats arrive from Signal's storage service, which is decision 032 and out of this run. Groups are therefore known from the first message in them (decision 014), and pins and mutes are columns waiting for 032.
### ios

- Tests (2026-12-20, pass): `LinkModelTests` (both paths, the rotating codes, every failure and what it offers, replacing another account's chats, too many devices).
- Built: the welcome, path, name, code, scan, waiting, syncing and failure screens. Known limit: the core has no sync progress, so the syncing screen counts contacts and groups. Not run: the views are only syntax-checked here, and the snapshots and the real phone checks wait for step 4 on the Mac.

### android

- deferred

### server

- Tests (`servers/link-helper`, 2026-12-14, pass): `d008_the_reply_is_handed_over_once_to_the_holder_of_the_token`, `d008_the_newest_address_is_given`.
- 2026-12-14: the helper got a linking address from Signal, from a development machine.
- 2026-12-16: Signal also answered a linking connection from a data centre address (`check-signal.sh` on a small server, deleted afterwards).
- Tests (2026-12-20, pass): `d008_the_reply_is_handed_over_once_to_flim_and_not_to_the_page`, `d008_a_reply_is_let_go_after_the_hold`, `d008_the_page_sees_the_newest_address_and_each_step`, `d008_only_one_flim_can_give_its_key_and_what_it_gives_is_checked`, `d008_a_source_can_start_only_so_many_sessions_and_only_the_page_may_use_the_helper`.
- Built: sessions started by the page, Flim's sealed key and pick-up token, the page's own token, one reply handed over once, limits per source address in memory, and the page's origin as the only one the browser may use the helper from.
- Not yet: the deployment at `link.flim.me` (decision 007), and the line that the helper logs nothing (the server has no access log; the deployment's check is decision 007's).

### site

- Tests (2026-12-20, pass, `website/test/link-page.test.mjs`, Chromium against the real helper and a stand-in for Signal's linking connection, with a script as Flim): `d008 the page walks through pairing, the Signal code and done, and nothing leaves but to the helper`, `d008 when the helper is gone the page says so and offers to start again`, `d008 the page does not work with the secret of another session`.
- Built: `/link`: the warning, the pairing code, the Signal code made from the address and Flim's key, done, and "Start again". Static, no third-party scripts, no cookies, and a content security policy that allows connections only to the helper. The QR library (MIT) is bundled.
- Not seen: the whole path with the camera, a computer and Signal (`MANUAL-TESTS.md`, Later); the page's wording in Finnish is not needed, as the site is in English.

## History

- 2026-12-13: proposed
- 2026-12-13: accepted
- 2026-12-14: core and server implementing: the first slice, to check the assumptions above
- 2026-12-16: the wait between Signal's reply and finishing was measured: 60 and 300 seconds work, 600 does not. The design now has the helper hold a reply for 4 minutes (was: up to 10 minutes from the start of the session), and says what the user sees when linking took too long. Edited in place at the project owner's instruction, although core and server were already implementing; the helper and the core were changed to match.
- 2026-12-20: server and site built; the page, not the app, starts the helper's session
- 2026-12-20: iOS written (built), not yet compiled on the Mac
