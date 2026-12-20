---
id: 005
slug: app-identity
title: App identity, icon and languages
kind: product
status:
  ios: built
  android: deferred
created: 2026-12-13
amends: []
---

# 005 — App identity, icon and languages

## Intent

Flim has its own name, identifiers, icon and language set wherever it appears on a phone.

## Acceptance

- [ ] The app is called **Flim** on the home screen, in system lists and in its own text.
- [ ] The icon, launch screen and notification icon all show the Flim mark, and stay readable in light, dark and tinted modes.
- [ ] Flim installs next to the Signal app and does not affect it.
- [ ] The app is fully available in English and Finnish. With any other phone language it appears in English, never with missing text.

## Non-goals

- Other languages for now.
- Choosing a language inside Flim. It follows the phone.
- In-app visual language (decision 006) and store artwork (decision 029).

Design: [`005-app-identity.design.md`](005-app-identity.design.md)

## Verification

### ios

- Tests (2026-12-20, pass): `StringCatalogTests` (every text has English and Finnish with the same placeholders, every text used in the code exists, and what the extension shows is in both catalogs).
- Built: the string catalogs, `InfoPlist.xcstrings` for the system's permission texts. Not run: the views are only syntax-checked here, and the snapshots and the real phone checks wait for step 4 on the Mac.

### android

- deferred

## History

- 2026-12-13: proposed
- 2026-12-13: accepted
- 2026-12-20: iOS written (built), not yet compiled on the Mac
