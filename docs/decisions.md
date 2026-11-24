# Decisions

One line each: date – decision – reason.

2026-11-24 – UI language is Russian only, texts in a resource file – the plan is Russian, multiple languages are after MVP.
2026-11-24 – GPU vendor for MVP is NVIDIA (`nvml-wrapper`); AMD is after MVP – the author's GPU is NVIDIA.
2026-11-24 – `docs/SPEC.md` is in English, UI strings quoted in Russian – project rule: docs in English; the original Russian plan stays in git history.
2026-11-24 – Stages are numbered 1–9 as in the plan; stage 1 is manual, `/run-stage` starts at 2 – keeps task IDs `S2-T1` aligned with the plan.
2026-11-24 – Russian UI texts are `const` strings in `src/text.rs` (Q1 option a) – no rc compiler step, compile-time checked.
2026-11-24 – A failed `tray::add` at start is logged, not fatal – `TaskbarCreated` re-adds the icons; a start without an icon is better than no process.
