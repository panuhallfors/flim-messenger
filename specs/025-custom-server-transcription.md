---
id: 025
slug: custom-server-transcription
title: Transcription with a custom server
kind: technical
status:
  core: accepted
created: 2026-12-13
amends: []
---

# 025 — Transcription with a custom server

## Intent

When the user has set up their own server (decision 024), Flim makes the title, summary and transcript with it, through the widely used OpenAI-compatible API.

## Acceptance

- [ ] With a custom server in use, every brief comes from that server.
- [ ] Audio and text go only to the addresses the user entered, and each key only to its own address.
- [ ] When the server refuses, is out of allowance, cannot be reached or answers strangely, the user sees the matching reason.

## Non-goals

- The setup screens (decision 024) and how briefs are shown and shared (decision 023).
- Running or recommending a server.
- Letting the user edit the prompts or choose a language.
- Services with another kind of API.

Design: [`025-custom-server-transcription.design.md`](025-custom-server-transcription.design.md)

## Verification

### core

- Tests: none yet

## History

- 2026-12-13: proposed
- 2026-12-13: accepted
