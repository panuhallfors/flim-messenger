---
decision: 006
slug: visual-language
created: 2026-12-13
---

# 006 — Visual language (design)

Companion to [`006-visual-language.md`](006-visual-language.md). **Replay-canonical** with that decision.

## Context

Flim restyles nothing: this is the whole visual language. Voice messages are its main feature, so recording is the primary action and reading summaries is the primary way to catch up.

## Product design

### Principles

1. **More air, clearer separation.** 20 pt screen margins. Lists sit in rounded, inset grouped cards.
2. **Colour is selective.** Surfaces, text and placeholder avatars are neutral. Colour marks only selection and control state, draft, your own messages, and the signature line. Unread is carried by contrast and weight, not by the accent.
3. **Three fill classes, kept apart.**

   | Class | Treatment | Applies to |
   |---|---|---|
   | **Primary action** | Solid `primary.fill` with a `primary.onFill` glyph / label. Never the accent. | Record (mic), Send, stop-and-send, sheet confirm ✓, primary buttons, Join/Accept-style CTAs |
   | **Platform state control** | `control.accent` | Toggle on-track, checkmarks, multi-select marks, slider fill, text caret, focused-field border |
   | **In-content selection** | Rainbow outline, no fill (dark: own messages also get a faint tint) | Active filter pill, segmented control selection, appearance choice, your own message bubbles |

4. **Glass secondary controls.** Secondary circular buttons, search fields, the strip pill, banners and the bottom bar are translucent glass, never tinted with the accent.
5. **Gradients are barely there.** Surfaces change at most ~2 % lightness top → bottom. The only visible gradients are the rainbow line and the rainbow outline.
6. **Thumb first.** Frequent actions live at the bottom: composer and strip in chats, search and compose on the chat list.

### Tokens

| Token | Light | Dark |
|---|---|---|
| canvas | `#f7f7f9` with top tint `oklch(0.962 0.014 292)` fading out by 38 % height | `#101116` with top tint `oklch(0.215 0.03 292)` fading by 38 % |
| surface (cards, others' bubbles) | `#ffffff → #fcfcfe` | `#1d1e26 → #1b1c23` |
| surface.border | `rgba(16,17,20,.05)`; bubbles `.08` | `rgba(255,255,255,.07)`; bubbles `.10` |
| surface.shadow | `0 1 2 /.04, 0 8 24 /.05` | `0 8 24 rgba(0,0,0,.35)` |
| divider | `#eeedf2`, 1 pt, inset to text start | `rgba(255,255,255,.07)` |
| text.primary | `#101114` | `#f2f2f6` |
| text.secondary | `#6c6f7b` | `#a3a6b5` |
| text.timestamp | `#6e7180` | `#9093a3` |
| text.brief (summary / transcript) | `#3d3f4b` | `#c9cbd6` |
| unread.strong | `#3f4150` | `#d6d7e0` |
| unread.soft | `#b4b6c0` | `#5b5e6b` |
| icon | `#26272e`, 1.7–1.9 pt stroke, outline only | `#e6e7ee` |
| avatar.initials bg / fg | `#eeeef2` / `#4c4f5a` | `#272830` / `#c9cbd6` |
| accent (strip caret, draft label) | `oklch(0.60 0.12 292)`; draft text `oklch(0.46 0.13 292)` | `oklch(0.72 0.12 292)`; draft `oklch(0.78 0.11 292)` |
| strip / peek surface | `#e6e6ec` | `#060709` |
| primary.fill / onFill | `#1f2027` / `#ffffff` | `#f2f2f6` / `#101116` |
| primary.shadow | `0 2 8 rgba(0,0,0,.18)` | same |
| control.accent | `oklch(0.50 0.13 292)` | `oklch(0.68 0.13 292)` |
| control.off / track / knob | `#e3e3e8` / `#e6e6ec` / `#ffffff` + `0 2 5 rgba(0,0,0,.2)` | `#3a3b42` / `#33343c` / `#ffffff` |
| sheet.canvas / sheet.dim | `#f2f2f5` / `#c9c9d1` | `#131419` / `#060709` |
| waveform played / unplayed | `#3f4150` / `#c3c5ce` | `#d6d7e0` / `#4a4c58` |
| player button bg | `#e6e6ec` | `#2c2d35` |
| link (semantic) | `#2a6fdb` | `#7aa7ff` |
| critical (semantic) | `#d1293d` | `#ff6b78` |
| success (semantic) | `#1f9d5a` | `#43cf86` |
| sender names (group) | per-user: e.g. `#b5482a`, `#1d7a6b`, `#3b5bb5`, `#8a5a00` | lightened: `#ff8f70`, `#5fd0bd`, `#8fa8ff`, `#e3b766` |

Semantic colours (critical, success, link, verification) are not the accent.

### Signature gradients

- **Rainbow line** (under large titles and chat headers): `linear-gradient(90deg, oklch(.66 .11 265), oklch(.62 .13 295), oklch(.68 .11 345))`; dark +0.06 lightness. 1.5 pt, 20 pt side insets, rounded ends.
- **Rainbow outline** (selection): `linear-gradient(105deg, oklch(.68 .11 250), oklch(.66 .12 292), oklch(.68 .11 340), oklch(.76 .10 55))`; dark +0.06 lightness. 1.5 pt around pills and segments.

### Your own messages

Your own bubbles must read as yours at a glance, also when they are as wide as others' (voice messages, long texts).

- **Light:** white fill, rainbow outline **2 pt**.
- **Dark:** faint violet tint fill `oklch(0.27 0.035 292) → oklch(0.26 0.035 292)`, brighter rainbow outline **1.8 pt** (`oklch(.80 .12 250), oklch(.78 .13 292), oklch(.80 .12 340), oklch(.86 .10 55)`).
- Right-aligned, tail corner bottom-right; read receipts only on your own messages.
- Others' bubbles: surface fill, hairline border, tail bottom-left; in groups with avatar and coloured sender name.

### Glass

- Light: fill `white @ 55 %`, blur ~14 pt, 1 pt border `white @ 85 %`, inner top highlight `white @ 90 %`, shadow `0 1 2 black @ 8 %`.
- Dark: fill `white @ 8 %`, border `white @ 14 %`, inner highlight `white @ 10 %`.
- On photos and video (camera, viewer, video): fill `white @ 14 %`, border `white @ 18 %`.
- Never tinted with the accent. **Reduce Transparency / Increase Contrast:** glass becomes an opaque `surface` with a visible border.

### Typography

System font, scales with Dynamic Type / font scaling. Large title 30 pt bold, tracking −0.8. Hero name 26 pt bold. Row name 17 pt semibold (650). Preview 15 pt, 2-line clamp. Timestamp 12.5 pt tabular digits. Bubble text 15.5 pt, bubble time 10.5 pt semibold. Brief title 15.5 pt semibold, brief body 14.5 pt / 1.4. Field labels and section headers 13 pt semibold secondary. Footnotes 13 pt secondary.

### Components

- **Chat header:** near-opaque bar (light `white @ 72 %` + blur; dark `#1e1f27 @ 86 %`), avatar 38 + name + subtitle (group members / status), rainbow line on its bottom edge. Tapping the name opens contact or group info. **No call buttons.** No back chevron on the chat itself (decision 011).
- **Composer:** glass "+" (40) · field (42 high, radius 21) · glass **camera** (42) · primary **mic** (42). With text in the field, the camera hides and the mic swaps to **Send** (primary, outline paper plane), same position and size. Focused field border `control.accent @ 45 %`, caret `control.accent`.
- **Strip** (decision 011): full-width band on the peek surface under the chat panel, 78 pt (keyboard down) / 54 pt (keyboard up); centred glass pill, 36 pt: up-caret + destination label ("Chats") + 6 pt `unread.strong` dot when there is unread elsewhere.
- **Bubble:** radius 20 with a 7 pt tail corner; timestamp inside.
- **Grouped card:** `surface`, radius 18, inset dividers.
- **Call event** (decision 018): centred pill in the timeline (radius 18, `surface @ 72 %`, hairline border): 32 pt icon circle (phone or video; missed in critical) + two lines: what happened / time · duration.
- **Banner:** floating glass card near the top (radius 24, stronger shadow), avatar + title + one line + dismiss (×). No other action.
- **Bottom bar (chat list):** glass search field (48 high, full radius) + glass compose button (48), 20 pt margins, above the home indicator.
- **Sheets:** `sheet.canvas`, 34 pt top corners, `sheet.dim` behind; glass ✕ leading, primary ✓ (or a primary capsule with a word) trailing.
- **Toggles / checkmarks / selection marks:** `control.accent`; knob always white.

### Dark mode

Every board exists in `dark/` except S25, S26, S30–S32, which are already full-screen dark media screens and identical in both modes. Dark uses the right-hand token column; QR codes stay dark-on-white so they scan.

### Accessibility

- Real buttons and links everywhere; icon-only buttons have labels (e.g. "Record voice message", "Take photo", "Show transcript").
- Colour is never the only cue: own messages also differ by side and outline; unread also by weight and the trailing mark; missed calls also by wording.
- Text contrast ≥ 4.5:1 for body and small labels. Touch targets ≥ 44 pt (player button uses a 44 pt hit area around the 36 pt circle).
- Recording works by tap alone (no hold needed). Reduce Motion: no waveform animation beyond the fill.

### Do not

- Fill Record, Send, ✓ or primary buttons with the accent or `control.accent`.
- Use the accent for unread.
- Tint glass, avatars or toggle knobs with the accent.
- Add the rainbow anywhere beyond the header line, selection outlines and own-message outlines.
- Add call buttons, call screens or a Calls tab (non-goal).
- Show the brief, its errors or a shared summary as a separate row in the chat (decision 023).

### Reference boards

`specs/boards/light/` and `specs/boards/dark/` hold one drawing per screen on a 390 × 844 pt phone (S34 is a larger sheet): a PNG for the picture and a `.dc.html` with exact values written inline. They are design sources, not app code, and the HTML may not render properly in a browser.

The full-screen dark media screens (S25, S26, S30–S32) look the same in both modes and exist only in `light/`.

Where a board and a decision disagree, the decision wins. Each screen's behaviour belongs to one decision:

| Boards | Decision |
|---|---|
| S01–S03 welcome, linking, naming | 008 |
| S04b about notifications | 022 |
| S05 transcription ask, S29 first voice message, S61 methods | 024 |
| S10–S12 chats (S10b–S10d, S12b: while syncing), search, new chat | 010 |
| S13, S14, S41 groups | 014 |
| S16, S40, S42 requests, contact info, safety number | 015 |
| S20, S23, S27, S43 chat, actions, links, disappearing messages | 012 |
| S21, S22 recording | 017 |
| S24–S26, S28, S30–S33 attachments, camera, media | 016 |
| S34 voice message states | 023 (player: 017) |
| S55–S58 calls | 018 |
| S60 settings | 019 |
| S62–S65 Flim account | 027 (screens: 024) |
| S66, S67 custom server | 025 (screens: 024) |

**Screens without a board yet.** Build them from the components here. The decision in brackets owns the screen:

- linking with Signal on the same phone, both steps (008)
- update required and unlinked states (003, 009)
- placeholder for messages Flim cannot show (013)
- question about sending summaries, and the "Share summary" action (023)
- Settings rows added after S60 was drawn (019)
- list of blocked people (015)
- playback speed button (017)

**Boards that differ from the decisions.** The decisions win until these are redrawn:

- S02: no "I scanned it" button (008)
- S23: "Delete" instead of "Delete for me" (012)
- S24: no GIF (016)
- S40, S41: no Mute (015, 014)
- S55, S56: no call length (018)
- S29 "Own messages - variant A+D (dark)" is an earlier study, not a screen
- S61: method order and copy (024: on this device first and recommended, then custom, then Flim)
- S62–S65: Flim setup is an invitation code, not email, plan or purchases (024, 027)
- S66: custom-server examples are Berget then Cortecs (024)

## Platform notes

- iOS: SwiftUI. Glass = `.glassEffect()`; honour `accessibilityReduceTransparency` / `colorSchemeContrast`. Rainbow outline = `RoundedRectangle` stroked with a `LinearGradient`. Large title 30 pt is a custom header, not the system large title.
- Android: Compose / Material 3. Glass = translucent surface + blur where available, otherwise opaque `surface` with border. Same tokens and rules.

## Open issues

_(none)_

## History

- 2026-12-13: first write
- 2026-12-13: updated the lists of missing and outdated boards
- 2026-12-14: removed the glass fallback for iOS versions below 26, which Flim does not support (decision 004)
- 2026-12-16: S61, S62–S65 and S66 differ from decisions 024 and 027 until redrawn
- 2026-12-24: S04 removed; added the syncing boards S10b–S10d and S12b (010)
