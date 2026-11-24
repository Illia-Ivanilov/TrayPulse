---
name: prepare-mr
description: Prepares the current feat/* or chore/* branch for a merge request into develop - runs checks, validates commits and diff size, and writes the MR title and description. Use when the user says "prepare MR" or "/prepare-mr".
argument-hint: "[--create]"
disable-model-invocation: true
---

# prepare-mr

Get the current branch ready for review by the reviewer agent, the user and teammates. Work through the steps in order and stop at the first blocker. Rules from `CLAUDE.md` apply.

## 1. Sanity checks

- Current branch must start with `feat/` or `chore/`. Never operate on `develop` or `main`; if on one of them, stop and tell the user.
- `git status` must be clean. If not, show what is uncommitted and ask the user what to do; do not commit or stash on your own.
- Never read or write `.env*` (except `.env.example`) or other secret files. Make sure the diff contains none (check `git diff --name-only develop...HEAD`); if it does, stop immediately.

## 2. Checks

Run the check command from `CLAUDE.md` (Commands) and show results briefly.

If a script does not exist yet (early stage 0), say so and skip it; do not invent replacements. Do not run paid evals or real external API calls. If anything fails, stop and report; do not weaken tests or lint rules to get green.

## 3. Commits and size

- Every commit on the branch since `origin/develop` must follow Conventional Commits: `type(scope): message`. List offending commits and propose the fix; do not rewrite history unless the user agrees.
- One commit per atomic task. Flag commits that mix several tasks or unrelated files.
- Count changed lines: `git diff --shortstat origin/develop...HEAD` (exclude lockfiles and generated files). Over about 500 lines: warn and suggest splitting the branch.

## 4. Spec check

- Find the requirement IDs (e.g. FR-x.y) and task ids from the commits and `docs/tasks/`. For each requirement, list its acceptance criteria from `docs/SPEC.md` and mark which test or change covers it. Missing coverage goes to the report as a gap.
- Check `docs/questions.md` and `docs/decisions.md`: unresolved questions related to this branch must be mentioned in the MR description.

## 5. MR text

Output a ready-to-paste merge request, target `develop`:

```
Title: <type>(<scope>): <short summary> (<requirement ID>)

## What
## Why
Requirements / tasks: ...
## How tested
(commands run and results; which acceptance criteria are covered)
## Notes for reviewers
(decisions made, open questions, known gaps, anything risky)
```

The description is in English, concise, based on the real diff, not on assumptions.

## 6. Hand off

- Report: branch name, commits (hash + subject), diff size, check results, gaps.
- Do not push or create the MR unless the user passes `--create` or explicitly asks. With `--create`: `git push -u origin <branch>` (only this branch, never `develop` or `main`) and create the MR into `develop` with the text above using `glab` (GitLab) or `gh` (GitHub), whichever matches the remote and is installed; otherwise print the push result and the MR text for manual creation. Reviewers are the user and teammates; add them only if the user gives their usernames.
- Remind the user that merging is done by a human after review.
