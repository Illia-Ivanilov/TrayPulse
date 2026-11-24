# Decisions

One line each: date – decision – reason.

2026-11-24 – UI language is Russian only, texts in a resource file – the plan is Russian, multiple languages are after MVP.
2026-11-24 – GPU vendor for MVP is NVIDIA (`nvml-wrapper`); AMD is after MVP – the author's GPU is NVIDIA.
2026-11-24 – `docs/SPEC.md` is in English, UI strings quoted in Russian – project rule: docs in English; the original Russian plan stays in git history.
2026-11-24 – Stages are numbered 1–9 as in the plan; stage 1 is manual, `/run-stage` starts at 2 – keeps task IDs `S2-T1` aligned with the plan.
2026-11-24 – Crate, exe, `%APPDATA%`/`%LOCALAPPDATA%` folders, mutex and registry value are named `traypulse` (was `taskmon`) – matches the repository; renamed before any code depended on it.
