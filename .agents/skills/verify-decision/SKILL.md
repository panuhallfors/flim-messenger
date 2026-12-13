---
name: verify-decision
description: >-
  Verify a Flim decision after implementation: run only the tests it needs,
  with Xcode on the Mac where required, then record the evidence and status.
  Use when the user runs /verify-decision or asks to verify decision NNN.
disable-model-invocation: true
---

# Verifying a decision

Check an implemented `specs/NNN-slug.md` against its acceptance criteria. Do not write features here. A small fix for a failing test is fine, followed by running it again.

If iOS is involved, this must run on the Mac with Xcode. If Xcode is missing, stop and say so. Core, server and website checks can run anywhere.

## Checklist

```
Verify progress:
- [ ] 1. Load — acceptance, design, pending checks, Mem0 for flaky tests
- [ ] 2. Test — only what this decision needs
- [ ] 3. Real device and official Signal apps, where needed
- [ ] 4. Record — evidence, acceptance, status
```

### 2. Test

Skip what this decision does not touch, and never run everything just in case.

| Check | When |
|---|---|
| Core tests | Logic in `core/` changed |
| Server tests | Something in `servers/` changed |
| iOS unit and snapshot tests | App logic or screens changed. Compare screens with their boards in `specs/boards/`, light and dark. |
| iOS UI tests | The interaction cannot be covered otherwise |
| Live test with Signal | The decision changes what is sent to or read from Signal |

Update a snapshot only when the visual change is intended and matches the design.

### 3. Real devices

Some things cannot be checked in a simulator: push, the notification extension's memory, the camera, and how messages look in official apps.

- Use dedicated test accounts. Never ask for or use someone's personal account, and never print credentials.
- Ask the user to do the steps that need a phone, one at a time, and record what they report.

### 4. Record

- In the decision: which tests ran, the results of real-device checks, and the date.
- Tick an acceptance bullet only with evidence.
- Set a component to `done` in the decision and `INDEX.md` when all its acceptance is verified and the work is committed to `dev`. Others stay as they are.
- If something could not be verified, say so plainly and leave the status at `built`.
- If verification shows that more than a small fix is needed, set the component back to `implementing`, with a History line, and say what is missing.

Do not commit, push or open a pull request unless asked.
