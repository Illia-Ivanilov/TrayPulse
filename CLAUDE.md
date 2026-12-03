# TaskBar Windows

A lightweight Windows 10/11 tray monitor in Rust: CPU, RAM, GPU temperature, mouse battery (2.4 GHz dongle) and a timer as tray icons with drawn digits. The full specification is `docs/SPEC.md` – it is the single source of truth for scope and requirements. Read the relevant section before starting any task; do not rely on memory of it.

## Hard constraints

- Never read, write or print real secrets: `.env`, `.env.*` (except `.env.example`), key files. Secrets only come from environment variables.
- Commits and PR descriptions carry no AI attribution: no `Co-Authored-By: Claude`, no "Generated with Claude Code" lines. The author is the human git user.
- UI texts and user-facing errors are in Russian, kept in resource files (not in components). Code, comments, commits, docs are English.
- No administrator rights and no drivers: only official Windows APIs, `asInvoker` manifest. Vendor DLLs, if ever needed, are loaded at runtime by full path; a missing DLL disables the source without errors.
- No `unwrap()` outside tests (`clippy::unwrap_used = "deny"`). One error enum per crate, no `anyhow` / `thiserror`.
- No async runtime, WebView or GUI framework. Memory budget: Private Bytes ≤ 10 MB after one hour, idle CPU < 0.5%; check both when adding a dependency.
- Windows APIs: verify signatures against learn.microsoft.com or the `windows` crate docs via Context7, never from memory.
- What cannot be verified from the terminal (icon look, real device, GDI leaks over a day) goes into a "check by hand" list; the task is not closed without the user's confirmation.
- Thresholds, limits, prices and other tunables are configuration, never hardcoded.
- Do not implement anything the spec marks "after MVP" / out of scope.

## Stack and layout

Rust (MSVC, edition 2024), single binary crate `traypulse`, official `windows` crate for Win32 (WinRT only after MVP), static CRT. Main thread: hidden window, message loop, 1 s timer, icons and CPU/RAM/GPU polling. One background thread for the mouse dongle (HID), results via `PostMessageW`.

```
src/main.rs        entry, single instance, window, message loop
src/app.rs         state, tick and menu command handling
src/tray.rs        Shell_NotifyIconW, menu, notifications
src/render.rs      text to HICON (GDI), pure formatting
src/config.rs      TOML, defaults, autostart
src/log.rs         file logger, panic hook
src/sources/       cpu.rs, mem.rs, gpu.rs, mouse.rs, timer.rs
docs/              SPEC.md, tasks/, decisions.md, questions.md, guidelines/
```

Created as needed, not up front. OS calls live in thin wrappers; computation lives in pure functions testable without hardware. Sources do not know about the tray; the tray does not know about sources.

## Commands

```
cargo fetch
cargo build   # once up front: a cold build is slow and must not happen first inside the Stop hook
cargo run
```

**Check command** (agents and skills run it before every commit; the only place to change it): `cargo fmt --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace`

(The Stop hook runs `cargo clippy --workspace --all-targets -- -D warnings` and `cargo test --workspace` when `.rs` or Cargo files changed, in the folder of `Cargo.toml` (root or `src-tauri/`). A timeout only warns, it does not block.)

## Workflow

Work is done per stage (spec "Stages" section) and per requirement ID (e.g. `FR-x.y`; add your own prefixes).

1. **planner** splits a requirement into atomic tasks `S<stage>-T<n>` in `docs/tasks/s<stage>-<id>.md`, each with its own tests. Wait for the user to approve the plan.
2. **coder** implements one task at a time with its tests, one commit per task (code + tests).
3. **reviewer** reviews the whole branch before the merge request, including that every acceptance criterion has a passing test.

Use `/agents` roles via subagents. Stage 1 (environment) is manual and done; `/run-stage` starts at stage 2. `/spec` interviews the user and writes or extends `docs/SPEC.md`; `/run-stage <stage|ID>` drives the whole loop; `/prepare-mr` gets a branch ready for review.

## When to stop and ask

Stop and ask the user (do not guess) when: the spec is unclear or contradicts reality; two reasonable designs exist; a change touches scope, security, data model or cost; a new dependency is needed. Use this template in `docs/questions.md` and in chat:

```
Problem:
Options (pros/cons):
Recommendation:
What is blocked:
```

Small decisions that do not need approval go to `docs/decisions.md` (date, decision, reason, one line each).

## Git

Two long-lived branches: `develop` is the integration branch, `main` holds releases only (humans merge `develop` into `main` and tag `v*`). Both must always build and pass the check command.
`feat/<id>-<slug>` short branches from fresh `develop` (e.g. `feat/fr-4-3-cpu-usage`), one per requirement or a complete part of it; `chore/<slug>` for setup work.
One commit per atomic task, Conventional Commits: `feat(cpu): usage from GetSystemTimes`.
One MR/PR per branch into `develop`, ideally under 400–500 changed lines, regular merge commit; do not rebase. Push only to your own branch; never to `develop` or `main`; never force-push shared branches. Merges are done by humans.

## Tools

- **Rust LSP** (plugin `rust-analyzer-lsp`, enabled in `.claude/settings.json`; needs `rustup component add rust-analyzer`): use it first to find definitions, references/callers and type errors; fall back to Grep/Glob for text search, non-Rust files, or when the LSP is not available (say so).
- **Context7** (MCP): fetch current library docs with Context7 before writing code against their APIs. Do not rely on remembered APIs. If it is not connected, say so.

## Guidelines

Short rules live in `docs/guidelines/`: `coding.md`, `testing.md` (add domain-specific ones as needed). Follow them; if a rule is wrong or blocks you, ask.
