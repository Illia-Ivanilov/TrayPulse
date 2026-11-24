---
name: spec
description: Interviews the user about the project and writes docs/SPEC.md (requirements with IDs, acceptance criteria, stages) plus fills the CLAUDE.md placeholders. Asks follow-up rounds until the spec is enough to start development. Use when the user says "/spec", "write the spec", "let's define the project".
argument-hint: "[short project idea]"
disable-model-invocation: true
---

# spec

Turn the user's idea into `docs/SPEC.md` that planner, coder and reviewer can work from. You interview, analyze, and write; you do not write code.

Talk to the user in their language. Write `docs/` and `CLAUDE.md` in English (project rule), quoting user-facing texts in the UI language.

## 0. Start

- If `docs/SPEC.md` already has real content (not the template stub), read it and `CLAUDE.md`, and go to step 2 to fill the gaps instead of starting over.
- Otherwise ask one open question (skip it if `$ARGUMENTS` already describes the project): what the project is, who it is for, what problem it solves, and anything already decided (stack, deadline, examples they like). Let them answer freely.

## 1. Analyze

After each answer, update a coverage checklist (keep it to yourself, show it on request). Mark each item **known**, **assumed** (you proposed a default) or **open**:

1. Goal and success: why it exists, what "done" looks like, deadline.
2. Users and roles: who uses it, what each role can do.
3. Core features: the user flows, each concrete enough to write acceptance criteria.
4. Scope: MVP vs "after MVP", explicit out of scope.
5. Data: main entities, ownership, what is stored, privacy.
6. Integrations: external APIs, payments, auth providers, email, files.
7. Non-functional: UI language(s), devices, accessibility, performance, security, expected load.
8. Stack, hosting and constraints: language/framework, database, budget (paid services allowed?), where it runs.
9. Content and design: who provides texts/images, references, branding.
10. Testing and quality expectations: which flows must have E2E tests.

Also note contradictions, risky or vague wording ("fast", "simple", "like X"), and features that imply hidden work (auth, payments, admin, notifications).

## 2. Ask in rounds

- One round = at most 5 questions, the most blocking first. Group related ones.
- Every question comes with your recommended answer or 2–4 options, so the user can reply "ok" or pick a number. Use the AskUserQuestion tool when the options are clear-cut; plain text for open questions.
- Do not ask what you can decide yourself with a sensible default: propose it as an assumption instead ("I'll assume X unless you say otherwise").
- Skip items that do not apply (no data → no data questions).
- After each round: a 2–3 line summary of what you learned, then the next round.
- After 4 rounds, if items are still open, offer to proceed with your assumptions marked as such.

## 3. Readiness check

Stop asking when all hold:

- Every checklist item is known, assumed (and the user saw the assumption), or not applicable.
- Every MVP feature has testable acceptance criteria (input → expected result).
- Stage 0 (setup) and stage 1 are defined well enough that the planner could split them into tasks without asking the user anything.

Then show a short outline (features with IDs, stages, key assumptions) and ask the user to confirm or correct it before writing.

## 4. Write

`docs/SPEC.md`, replacing the stub:

```
# <Project> – Specification (v1.0, <date>)
## 1. Goal and success criteria
## 2. Users and roles
## 3. Scope (MVP / after MVP / out of scope)
## 4. Functional requirements
### FR-1 <Area>
#### FR-1.1 <Feature>
Description. Acceptance criteria:
- AC1: given … when … then …
## 5. Data model (entities, fields, ownership)
## 6. Integrations
## 7. Non-functional requirements (NFR-n)
## 8. Testing levels (unit / integration / E2E – what goes where)
## 9. Stages
| Stage | Requirements | Transition criterion |
## 10. Assumptions and open questions
```

Use other ID prefixes (DATA-n, NFR-n, …) where they help; mark later items "after MVP". Keep it as short as the project allows.

Also:
- Fill the `{{…}}` placeholders in `CLAUDE.md` (description, UI language, stack, directory layout, layering rules) and add project-specific hard constraints.
- Assumptions the user accepted → `docs/decisions.md` (date – decision – reason). Questions still open → `docs/questions.md` with the template from `CLAUDE.md`.
- Do not commit; tell the user which files changed.

## 5. Next step

Tell the user: review `docs/SPEC.md`, then commit it and run `/run-stage 0`.
