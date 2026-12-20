---
id: 024
slug: transcription-setup
title: Transcription setup
kind: product
status:
  core: built
  ios: built
  android: deferred
created: 2026-12-13
amends: []
---

# 024 — Transcription setup

## Intent

The user chooses where voice messages become text: their phone, a server they name, or Flim's own service. Flim recommends the phone, asks once after linking, and makes setup easy to find when it is missing.

## Acceptance

- [ ] Settings has Transcription as its first choice, showing which method is in use.
- [ ] Before choosing, the user sees in plain words where the audio and the surrounding messages go with each method, and that the phone is what Flim recommends.
- [ ] A method is used only after its setup is finished. Switching back to an earlier one does not need its setup again.
- [ ] A person who has never used an API can set up a server of their own by following the screen, and a check shows that it works before it is used.
- [ ] If the phone cannot do it itself, that choice is still visible and says why.
- [ ] After linking, the user is asked to choose a method, and can skip it.
- [ ] The first voice message seen without a method has a clear button for setting it up. After that, a quiet link remains.

## Non-goals

- How each method works (decisions 025–027).
- Using a method without choosing it. There is no default.

Design: [`024-transcription-setup.design.md`](024-transcription-setup.design.md)

## Verification

### core

- Tests (2026-12-20, pass): `d024_the_check_makes_a_brief_of_the_sample_and_says_why_if_it_cannot`, and for the code check of Flim's service `d027_an_unknown_or_revoked_code_is_refused_and_the_check_tells_which`.
- Built in the core: the check with a sample recording (`brief_check_method`), the check of an invitation code (`brief_check_code`), and the flag that a method is in use (`brief_method_in_use`). Keys and codes come from the app's secure storage with each call; the core keeps none. The screens and the sample clip are the app's.

### ios

- Tests (2026-12-20, pass): `BriefTests` (the choice, the check before use, an earlier setup staying, the two kinds of refused code).
- Built: the choice, the custom server, the invitation code, the question after linking, the first voice message block, and keys in the Keychain. Built later the same day: the check returns the title and summary it made, and the screen shows them. The sample clip is made on the Mac with `scripts/make-sample-clip.sh`. Not run: the views are only syntax-checked here, and the snapshots and the real phone checks wait for step 4 on the Mac.

### android

- deferred

## History

- 2026-12-13: proposed
- 2026-12-13: accepted
- 2026-12-16: on this device first and recommended; Flim behind an invitation code; no subscriptions or in-app sales
- 2026-12-20: core built
- 2026-12-20: iOS written (built), not yet compiled on the Mac
- 2026-12-20: the check returns the brief it made, and the screen shows it
