---
name: run-stage
description: Dispatcher for the development flow. Runs planner, coder and reviewer subagents in order for one stage or one requirement (e.g. FR-x.y) from docs/SPEC.md, with human checkpoints. Use when the user says "run stage N", "do <requirement ID>" or "/run-stage".
argument-hint: "<stage number | requirement ID> [plan-only]"
disable-model-invocation: true
---

# run-stage

Run the flow for the target in `$ARGUMENTS` (a stage number from the spec Stages section, or a requirement ID such as `FR-4.3`). If the target is missing or ambiguous, ask the user.
Subagents are in `.claude/agents/`. Rules from `CLAUDE.md` always apply. Never skip a checkpoint.

## 0. Preconditions

- `git status` must be clean and the current branch must be `develop` (or the target's own `feat/*` branch). Otherwise stop and tell the user.
- Read the target in `docs/SPEC.md` (stage row in the Stages section, or the requirement with its acceptance criteria) and the sections it points to. Do not work from memory of the spec.
- Task file: `docs/tasks/s<stage>-<slug>.md` (stage) or `docs/tasks/s<stage>-<id>.md` (requirement, e.g. `s5-fr-4-3.md`).

## 1. Plan (checkpoint A – user approval)

- If the task file does not exist, delegate to the `planner` subagent with the target and the spec section.
- Show the user the task list (ids, titles, size, dependencies) and the planner's open questions.
- **Stop and wait for approval.** Do not code before it. If open questions block tasks, handle them via section 4 first.
- If `$ARGUMENTS` contains `plan-only`, stop here.

## 2. Branch

- Create the branch from fresh `develop` (`git pull` first): `feat/<id>-<slug>` for a requirement (e.g. `feat/fr-4-3-search`). For a stage without a single requirement (e.g. stage 0) use `chore/s<stage>-<slug>`.
- One branch per requirement or complete part of it. Keep the MR under about 400–500 changed lines: if the plan is bigger, propose splitting it into several branches and ask the user.

## 3. Task loop (repeat for each task in order, respecting dependencies)

1. Delegate to `coder` with the task id and the task file. One task = one commit with its code and tests, `type(scope): message`.
2. Mark the task done in the task file and move on to the next task.
3. For the next task of the same requirement, continue the same coder with `SendMessage` (task id only; it already has the spec and code in context) instead of spawning a new one. Spawn a fresh coder when the requirement changes, after 4 tasks in one coder, or when the coder reports a large or confused context.

At stage 0 use only coder (no reviewer) unless the user asks otherwise. Many stage 0 tasks are configuration or decisions, not code: for those, prepare the change or a recommendation and ask the user instead of deciding.

## 4. Questions and blockers (checkpoint B)

Stop and ask the user, instead of choosing silently, when: the spec is unclear or contradicts reality; two reasonable designs exist; scope, security, data model, cost or a new dependency is involved; a task needs real paid API calls or secrets; an agent reports it is blocked. Use the template from `CLAUDE.md` (Problem / Options with pros and cons / Recommendation / What is blocked), append it to `docs/questions.md`, then wait. Record small decisions that need no approval in `docs/decisions.md` (date – decision – reason).

## 5. Review (checkpoint C – from stage 1)

- After the last task: run the check command from `CLAUDE.md`.
- Delegate to `reviewer` for the whole branch. Blockers go back to `coder`. Show the user the remaining Should fix / Nit items.

## 6. Hand off (checkpoint D – user merges)

- Run the checks (or the `prepare-mr` skill). Do not rebase; merging is a normal merge commit done by a human.
- Output a report: what was done per task, tests run, open questions, MR title and description (what, why, requirement/task ids, how tested; reference the acceptance criteria).
- Do not push, open the MR or merge unless the user explicitly asks. Never push to `develop` or `main`; MRs target `develop`.
- When the whole stage is complete (all requirements of the stage merged), remind the user to check the transition criterion from the spec Stages section and add a CHANGELOG entry.

## Rules

- Delegate each step to the right subagent; do not write product code yourself in this skill.
- Pass subagents only what they need: target id, task id, file paths. They read the spec themselves.
- Never read or write `.env*` (except `.env.example`) or other secret files; never run paid evals or real external API calls unless the user asks.
- Keep progress visible: a short status line after each task (task id, result, commit hash).
