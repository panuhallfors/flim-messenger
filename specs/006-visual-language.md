---
id: 006
slug: visual-language
title: Visual language
kind: product
status:
  ios: built
  android: deferred
created: 2026-12-13
amends: []
---

# 006 — Visual language

## Intent

Flim has one look of its own: calm neutral surfaces, glass secondary controls, one signature gradient, and colour only where it means something. This decision holds the tokens, components and rules. What each screen does belongs to its own decision.

## Acceptance

- [ ] Every screen in light and dark reads as the same app, and matches its reference board.
- [ ] Your own messages are easy to tell from other people's, in light and dark.
- [ ] The most used actions are within reach of the thumb.
- [ ] The app stays usable and readable with large text, Increase Contrast, Reduce Transparency and Reduce Motion.

## Non-goals

- What the screens do.
- A custom typeface. The system font stays.
- Tablet layouts.
- Icon and launch artwork (decision 005).

Design: [`006-visual-language.design.md`](006-visual-language.design.md)

## Verification

### ios

- Tests (2026-12-20, pass): `PaletteTests` (colours from the tokens, contrast of text and controls in both appearances).
- Built: the tokens, glass, cards and the shared components, and `FlimSnapshotTests` with a snapshot for the boards whose screens need only values (S01, S01b, S02 failure, S04, S04b, S05). The other boards need fixtures made on the Mac. Not run: the views are only syntax-checked here, and the snapshots and the real phone checks wait for step 4 on the Mac.

### android

- deferred

## History

- 2026-12-13: proposed
- 2026-12-13: accepted
- 2026-12-14: no look for iOS versions below 26
- 2026-12-20: iOS written (built), not yet compiled on the Mac
