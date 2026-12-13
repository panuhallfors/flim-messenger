---
name: implement-decision
description: >-
  Implement a Flim decision in the components it lists: plan first, code only
  after the user accepts the plan. Use when the user runs /implement-decision,
  or asks to implement or build decision NNN.
disable-model-invocation: true
---

# Implementing a decision

Turn `specs/NNN-slug.md` and its design into working code. Writing or changing the decision itself is `/decision`. Xcode and simulator runs are `/verify-decision`, on the Mac.

This skill is meant for the Linux devcontainer. Rust, server and website work can be built and tested here. Never run `xcodebuild` or simulators from it. The Mac uses the same checkout, so nothing needs to be pushed in between.

If the user names no number, ask, or confirm the obvious one from `specs/INDEX.md`.

## Checklist

```
Implement progress:
- [ ] 1. Load — decision, design, earlier decisions it uses, AGENTS.md, Mem0
- [ ] 2. Scope — components now, non-goals, decisions that must come first
- [ ] 3. Plan — accepted by the user before any code
- [ ] 4. Prove early — check the risky assumptions first
- [ ] 5. Implement and test
- [ ] 6. Hand off
```

### 1–2. Load and scope

- Set each component's status to `implementing` in the decision and `INDEX.md`, with a History line.
- Implement only the components that are not `deferred`.
- If an earlier decision it depends on is not in place, say so before planning.
- Non-goals are hard stops. If the scope grows, stop and use `/decision`.

### 3. Plan

No code before the user accepts the plan. Use plan mode if it is available. The plan covers:

- what goes in the core and what in the apps or servers
- files and types, data flow, storage changes, edge cases
- tests, named after the decision
- what must be verified on the Mac or on a real phone

Keep implementation detail in the plan, not in the design. If planning shows a problem in the decision, take it to `/decision`.

### 4. Prove early

If the decision lists assumptions under **Prove early**, build the smallest real slice that tests them first. It is the start of the real code, not a throwaway. Record the result and date in the decision. If one fails, stop and discuss.

### 5. Implement

- Follow the accepted plan. If reality forces a real change, get it accepted first.
- Core first, then servers, then apps.
- Run the tests that can run here.
- Do not commit unless asked.

### 6. Hand off

- Fill in the decision's Verification section: what was tested, and what is waiting for the Mac or a real phone.
- Do not tick acceptance bullets or mark anything `done` here.
- Tell the user what to run next, normally `/verify-decision NNN`.
