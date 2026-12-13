---
decision: 005
slug: app-identity
created: 2026-12-13
---

# 005 — App identity, icon and languages (design)

Companion to [`005-app-identity.md`](005-app-identity.md). **Replay-canonical** with that decision.

## Context

The masters for the mark are in `specs/brand/`.

## Product design

### Name

- **Flim** everywhere the app is named briefly.
- **Flim Messenger** as the name in app stores (decisions 029–031), in legal and other long texts, and where "Flim" alone would be unclear to someone who does not use it (decision 023).

### Identifiers

- Product id: `me.flim`. iOS app group: `group.me.flim`. Extensions hang off the product id.
- Every build uses these ids from the start, including development builds. There is no separate development id, so nobody ever has to switch and link again.
- A development build therefore replaces the Flim already on a phone and opens its data. Develop on the simulator or a phone that does not hold a personal Flim.

### Icon and launch screen

| Master | Use |
|---|---|
| `flim-logo-master-light.jpeg` | Light icon |
| `flim-logo-master-dark.jpeg` | Dark icon |
| `flim-logo-master-tinted.jpeg` | Tinted or single-colour icon |
| `flim-logo-master-transparent.png` | Android adaptive foreground, notification icon, layered uses |
| `flim-splash-master.jpeg` | Launch screen |

- Every shipped image is derived from these. Very small sizes may use a simplified version of the same mark.
- Android adaptive background: a plain field matching the light or dark master.

### Languages

- English (British spelling) is the source, with Finnish added in the same change. A feature is not done while a text is missing in either.
- English is the fallback.
- Text that travels to other people, such as the line above a shared summary (decision 023), uses the sender's app language.
- The same key names are used on iOS and Android.

## Platform notes

- iOS: one string catalog, with generated accessors. Text used by the notification extension is included in the extension.
- Android: `values` (English) and `values-fi`.
- iOS: register `me.flim`, its extensions and `group.me.flim` in Flim's Apple developer team before the first build.

## Open issues

_(none)_

## History

- 2026-12-13: first write
- 2026-12-13: store listings are named "Flim Messenger"; "Flim" stays the name elsewhere
- 2026-12-13: `me.flim` for every build; dropped `me.flim.dev`
