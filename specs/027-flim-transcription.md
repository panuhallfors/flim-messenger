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

When the user has chosen Flim's service (decision 024), it makes the title, summary and transcript on servers in the EU with strict zero-data retention. Access is by invitation code only.

## Acceptance

- [ ] With Flim's service in use, every brief comes from it, and the user needs no key or technical knowledge beyond the invitation code.
- [ ] A valid invitation code turns the method on. A bad or revoked one is refused.
- [ ] Nothing about the voice message is kept after the answer has been given.
- [ ] The service does not know which Signal account the user has, and does not collect email addresses.
- [ ] Invitation codes can be generated, revoked or removed outside the app.

## Non-goals

- The setup screens (decision 024) and how briefs are shown and shared (decision 023).
- Selling subscriptions, plans, promo codes or in-app purchases.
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
- 2026-12-16: invitation codes instead of email accounts and plans; no paid transcription
