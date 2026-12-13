---
name: implement-decision
description: >-
  Implement a Flim decision in the components it lists: plan first, then build,
  stopping only for choices that belong to the user. Use when the user runs /implement-decision,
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
- [ ] 3. Plan — technical plan before any code; ask only about the user's choices
- [ ] 4. Prove early — check the risky assumptions first
- [ ] 5. Implement and test
- [ ] 6. Hand off
```

### 1–2. Load and scope

- If a component is still `draft`, stop and ask the user to accept the decision first, with `/decision`.
- Set each component's status from `accepted` to `implementing` in the decision and `INDEX.md`, with a History line.
- Implement only the components that are not `deferred`.
- If an earlier decision it depends on is not at least `built`, say so before planning.
- Non-goals are hard stops. If the scope grows, stop and use `/decision`.

### 3. Plan

Write the plan before any code, then continue straight to building it. The user does not need to approve it, so do not use plan mode. The plan covers:

- what goes in the core and what in the apps or servers
- files and types, data flow, storage changes, edge cases
- tests, named after the decision
- what must be verified on the Mac or on a real phone

Stop and ask the user, with a recommendation, only when:

- there is a real dilemma: the decision and design leave open a choice with consequences the user would care about
- a technology must be chosen that no decision names, such as a framework, a significant dependency or a service
- the architecture would change: what belongs to which component, a protocol, or how data is stored in a way that is hard to change later

Settle everything else yourself, and mention the choices worth knowing in the hand-off.

Keep implementation detail in the plan, not in the design. If planning shows a problem in the decision, take it to `/decision`.

### 4. Prove early

If the decision lists assumptions under **Prove early**, build the smallest real slice that tests them first. It is the start of the real code, not a throwaway. Record the result and date in the decision. If one fails, stop and discuss.

### 5. Implement

- Follow the plan, and adjust it when reality requires. If the change is one of the cases in step 3, stop and ask first.
- Core first, then servers, then apps.
- Run the tests that can run here.
- Do not commit unless asked.

### 6. Hand off

- Fill in the decision's Verification section: what was tested, and what is waiting for the Mac or a real phone.
- Set each finished component to `built` in the decision and `INDEX.md`, with a History line, when its code is written and the tests that can run here pass. Otherwise leave it at `implementing` and say what is missing.
- Do not tick acceptance bullets or mark anything `done` here.
- Tell the user what to run next, normally `/verify-decision NNN`.
