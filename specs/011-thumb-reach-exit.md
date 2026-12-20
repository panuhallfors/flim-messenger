---
id: 011
slug: thumb-reach-exit
title: Thumb-reach exit from a chat
kind: product
status:
  ios: built
  android: deferred
created: 2026-12-13
amends: []
---

# 011 — Thumb-reach exit from a chat

## Intent

Leaving a chat is as easy as opening it: the chat grows out of its row in the list, and a full-width strip under it, in reach of the thumb, takes the user back.

## Acceptance

- [ ] Holding the phone in one hand, a person can open a chat and return to the list with the thumb alone, without shifting their grip.
- [ ] The way back is visible whenever a chat is open, reading or writing. It can be found without knowing a gesture, and says where it leads.
- [ ] Returning while writing does not lose the draft.
- [ ] Opening and closing feel like the same chat moving out of its place in the list and back.
- [ ] It works the same in either hand.
- [ ] It works with a screen reader, large text and reduced motion.

## Non-goals

- A back arrow in the top corner of a chat.
- Swiping back from the middle of a chat. Each platform's usual back gesture, from the edge of the screen, still works.
- Swiping between chats.
- A setting for left- or right-handedness.
- The strip on screens opened from inside a chat, such as contact info, media and settings. They use the platform's normal back.
- Tablet or split layouts.

Design: [`011-thumb-reach-exit.design.md`](011-thumb-reach-exit.design.md)

## Verification

### Prove early

Check these on real devices or services as soon as the code allows, before building further on them.

- The opening animation stays smooth on the slowest supported phone, with a long chat and a long list.
- Swiping back from the edge, swiping a message to reply (decision 012) and scrolling work together on a real phone, without one setting off another.

### ios

- Tests (2026-12-20, pass): `ChatTransitionTests` (frames, the close threshold and flick speed, the strip, the edge swipe).
- Built: the popup from the row or the strip, closing with the strip and the edge swipe. Not run: the views are only syntax-checked here, and the snapshots and the real phone checks wait for step 4 on the Mac.

### android

- deferred

## History

- 2026-12-13: proposed
- 2026-12-13: no swiping back from the middle of a chat; gestures together added to Prove early
- 2026-12-13: accepted
- 2026-12-20: iOS written (built), not yet compiled on the Mac
