---
id: 027
slug: flim-transcription
title: Flim's transcription service
kind: technical
status:
  core: accepted
  server: accepted
created: 2026-12-13
amends: []
---

# 027 — Flim's transcription service

## Intent

When the user has chosen Flim's service (decision 024), it makes the title, summary and transcript on servers in the EU. The service also holds the accounts and plans for it.

## Acceptance

- [ ] With Flim's service in use, every brief comes from it, and the user needs no key or technical knowledge.
- [ ] The user can sign in with an email address and a code, and get a free plan with a promo code.
- [ ] A free plan covers up to 100 briefs a day. Going over says that a larger plan is needed.
- [ ] Nothing about the voice message is kept after the answer has been given.
- [ ] The service does not know which Signal account the user has.

## Non-goals

- The setup screens (decision 024) and how briefs are shown and shared (decision 023).
- Selling subscriptions. The app shows them as coming later, and a later decision adds them.
- Uninterrupted service.

Design: [`027-flim-transcription.design.md`](027-flim-transcription.design.md)

## Verification

### core

- Tests: none yet

### server

- Tests: none yet

## History

- 2026-12-13: proposed
- 2026-12-13: accepted
