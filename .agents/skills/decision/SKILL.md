---
name: decision
description: >-
  Write a new Flim decision and its design in specs/, or amend one. Use when
  the user runs /decision, asks to create or change a decision, or wants
  behaviour that no decision covers yet.
disable-model-invocation: true
---

# Writing a decision

Write or amend one **decision** and, unless it is trivial, its **design**. Do not implement anything in this skill.

Read first: the Decisions section in the top-level `AGENTS.md`, `specs/INDEX.md`, the templates, and every decision this one touches. Search Mem0 (`user_id: flim`) for earlier rejections and preferences.

## Checklist

```
Decision progress:
- [ ] 1. Discover — context, and only the questions needed to pick a shape
- [ ] 2. Draft — files and INDEX row, status `draft`
- [ ] 3. Challenge — push back and edit the files until the user is happy
- [ ] 4. Confirm — acceptance by the user, paths and anything still open
```

### 1. Discover

Ask only what you need to choose the number, slug, kind, components, and whether a design is needed. Look for gaps in:

- **Outcome:** what becomes true for the user or the project?
- **Scope:** one intent, or several that should be split?
- **Non-goals:** what must stay out?
- **Amending:** does it conflict with an earlier decision? Check that decision's status. If any component is `implementing`, `built` or `done`, leave it alone and write a new decision with `amends:`. Otherwise edit it in place. See `AGENTS.md`.
- **Signal:** does it depend on how Signal's servers or official apps behave? Check that in Signal's public source, and write down what you found and when.
- **Privacy:** does anything new leave the phone, or reach a Flim server? Check it against decision 001.

If the conversation had several candidates, write up the last one the user settled on, not a mix.

### 2. Draft

Write files early and refine them there, not in chat.

1. Next number = highest in `INDEX.md` + 1.
2. Copy the templates to `specs/NNN-slug.md` and `specs/NNN-slug.design.md`.
3. List only the components involved under `status:`.
4. Add the row to `INDEX.md`.
5. If it brings or takes over a board, name the board in its Context. Change the table in decision 006 only if 006 has not started implementing.

Assumptions that could overturn the decision go under **Prove early**. Do not add sections for rejected alternatives or follow-up ideas. A rejection worth remembering gets one line in Notes.

### 3. Challenge

Do not rubber-stamp. Raise concrete objections, then edit the files with what was agreed, and say briefly what changed.

- Does an existing decision already cover this?
- Are acceptance bullets outcomes, or mechanism in disguise?
- Is the design the same for iOS and Android?
- What does it show to people using official Signal apps?
- What happens offline, after a restart, with blocked people, in message requests, and when the message disappears?

### 4. Confirm

When the user accepts the decision, set its `draft` components to `accepted` in the decision and `INDEX.md`, with a History line. Until then they stay `draft`.

Report the paths, and any open issues or assumptions to prove. Do not commit unless asked.
