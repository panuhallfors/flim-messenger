---
id: NNN
slug: short-kebab-name
title: Human title
kind: product      # product | technical
status:            # only the components involved: core, ios, android, server, site
  core: draft      # draft | accepted | implementing | built | done | withdrawn | deferred
  ios: draft
  android: deferred
created: YYYY-MM-DD
amends: []         # e.g. [011]
---

# NNN — Title

## Intent

One or two sentences. What becomes true for the user, or for the project if the decision is technical?

## Acceptance

Outcomes somebody could confirm, worded so they survive any reasonable implementation. A handful, not a checklist of the design. For a product decision, each can be confirmed by using the app. For a technical one, by running, building or inspecting the system.

Mechanism, limits, timings, texts, layout and edge cases belong in the `.design.md`. If a bullet would change when the design changes, it is too specific.

- [ ] …

## Non-goals

What this decision does not do.

## Notes

Facts and sources the decision relies on, with dates. Leave out if there are none.

Design: `NNN-slug.design.md` | none

## Verification

### Prove early

Assumptions that could overturn the decision, to check on real devices or services before building further. Leave out if there are none.

### core

- Tests: (paths or "none yet")

### ios

- Tests: (paths or "none yet")
- Agent UI: none | see below

### android

- deferred

## Agent UI

Optional. Steps for an AI agent to drive the real app, only for interaction that ordinary tests cannot cheaply cover. Each step names the acceptance bullet it checks. Leave out by default.

## History

- YYYY-MM-DD: draft
