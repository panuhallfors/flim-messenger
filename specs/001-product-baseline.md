---
id: 001
slug: product-baseline
title: Product baseline
kind: product
status: {}
created: 2026-12-13
amends: []
---

# 001 — Product baseline

## Intent

Flim is an independent, open-source messenger for people who already have a Signal account. It links to that account as an extra device, talks directly to Signal's servers, and makes voice messages easy to skim. This decision sets the limits every later decision works within.

## Acceptance

- [ ] A person with a Signal account can use Flim without registering anything new. Signal on their phone stays the main device.
- [ ] Flim says plainly that it is independent of Signal, and does not use Signal's logo or present itself as Signal.
- [ ] Anyone who gets Flim can also get the complete source of the version they have, including Flim's servers, under AGPL-3.0.
- [ ] Flim sends no analytics, usage data or automatic crash reports.
- [ ] Flim never charges for access to Signal.
- [ ] Flim's servers never receive message content, with one exception: voice messages and chat context, when the user has chosen Flim's own transcription service.

## Non-goals

- Registering a Signal account, or being its main device.
- Managing what Signal already owns: profile, phone number, PIN, username, other linked devices.
- Stories and payments.
- Placing or answering calls.
- A web or desktop app.
- A tablet layout.

## Notes

- **Platforms:** iOS first. Android follows with the same core and the same product design.
- **Licence:** libsignal and libsignal-service-rs are AGPL-3.0, so Flim is too. Flim's own code also gets an additional permission for the App Store (decision 030). New source files carry `Copyright <year> Panu Hällfors` and `SPDX-License-Identifier: AGPL-3.0-only`.
- **Signal's position:** libsignal's README says use outside Signal is unsupported. Signal's terms do not mention third-party clients, but forbid "unauthorized" access, charging for its services and using its trademarks. Signal could block Flim at any time. Flim accepts that risk, does not hide what it is (decision 003), and does not try to get around a block.
- **Naming Signal:** plain descriptions such as "links to your Signal account" are fine. Signal's name in the product name, its logo, or anything implying endorsement is not.

Design: none

## Verification

- By review: no component implements this decision on its own.

## History

- 2026-12-13: proposed
- 2026-12-13: blocking and the list of blocked people are in Flim too (decisions 015, 019)
- 2026-12-16: removed paid Flim transcription from the baseline (decision 027)
