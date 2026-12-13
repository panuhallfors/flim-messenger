---
decision: 011
slug: thumb-reach-exit
created: 2026-12-13
---

# 011 — Thumb-reach exit from a chat (design)

Companion to [`011-thumb-reach-exit.md`](011-thumb-reach-exit.md). **Replay-canonical** with that decision.

## Context

Messengers usually put the way back in the top corner, far from the thumb, or rely on a swipe that competes with swipes on messages. Looks are decision 006. The strip appears on boards S16 and S20–S24.

## Product design

### Opening and closing

- Tapping a row expands it into the chat. Closing runs the same movement back to the row.
- The frame grows (width, height, corner radius) and its content is laid out again inside. It is not scaled as a picture, which would stretch the text.
- The row's content fades out in the first third, and the chat's content fades in during the second half. The picture and name travel from the row to the chat header.
- One progress value from 0 to 1 drives everything, with a spring that can be interrupted at any moment. Without a gesture, opening takes about 220 ms and closing about 160 ms.
- The chat is prepared when the finger touches the row, so content is ready before the movement starts.
- **If the row has moved**, close to its new place. If it is off screen, shrink towards that edge and fade.
- **If there was no row** (opened from a notification or search), rise from the strip and close by fading there.
- **Reduced motion:** a plain crossfade. The same applies to phones that cannot keep the animation smooth.

### The strip

- The chat is a popup over the list. The strip sits directly under it across the full width, and is always there while the chat is open, also with the keyboard up.
- It shows an **upward caret** and the **name of the list**, "Chats". With the largest text sizes, the caret alone. Never the name alone.
- The **whole strip** can be tapped, not just the label.
- A small, still dot shows that there is something unread in other chats. No count, no animation.
- The area behind it is a plain surface, never a readable row that looks like another chat to open.
- The first time a chat is opened, the label is briefly emphasised. There are no other hints.
- A light haptic confirms closing.

### Closing

- **Tap** the strip. This always works and is the main way.
- **Drag it up** to scrub the closing movement. Letting go past halfway, or with a quick flick, completes it. Otherwise it springs back. Dragging down does nothing.
- **The platform's usual back** (edge swipe on iOS, back on Android, the screen reader's escape gesture) runs the same closing movement. The edge swipe follows the finger, like dragging the strip.

A back swipe starts only at the edge of the screen, and there it wins over everything else. Anywhere else, a sideways drag on a message is a reply (decision 012).

### With the keyboard up

From top to bottom: chat with its composer, strip, Flim's own suggestion bar if there is one (such as mentions), keyboard.

- The strip still closes the chat. It is not a button for hiding the keyboard.
- Android's back button first hides the keyboard, then closes the chat.
- Dragging down on the messages hides the keyboard as usual, and never continues into closing the chat.
- There is a clear gap between Send and the strip, and between the strip and the keyboard, so a slip of the finger does not close the chat.
- Panels that belong to the composer, such as the attachment tray and recording, stay above the strip.

### Around it

- The latest message and typing indicators sit above the strip, never behind it.
- Menus and messages that appear briefly do not cover it.
- With the keyboard down, its drag area stays clear of the system's home gesture.
- On the smallest phones with the keyboard up, only a little of the chat is visible. That is accepted: the strip does not hide or shrink below a comfortable touch size.
- The same layout is used when the phone is turned sideways.

### Drafts

Leaving with text in the field keeps it. The row the chat returns to shows "Draft:" with the text.

### Accessibility

The strip is a real button with the label "Back to Chats", placed right after the composer in reading order. It grows with text size, and it does not rely on colour or blur alone to be seen.

## Platform notes

- iOS: our own popup and transition, not Apple's navigation stack, so one movement covers opening, the strip and the edge swipe. iOS does not give such a popup a back gesture, so Flim adds the edge swipe itself, with priority over the gestures in the chat. If Apple's navigation is used after all, turn off its swipe back from anywhere on the screen (iOS 26 and later) in chats. Respect the safe area.
- Android: Material container transform and predictive back, driven by the same progress. The system provides the back gesture on both edges.

## Open issues

_(none)_

## History

- 2026-12-13: first write
- 2026-12-13: the edge swipe on iOS is provided by Flim, and only starts at the edge
