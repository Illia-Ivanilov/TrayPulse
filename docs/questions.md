# Questions for the user

Template: Problem / Options (pros/cons) / Recommendation / What is blocked.

Problem: rust-analyzer and `cargo` (the Stop hook, the check command) share `target/` and can block each other ("waiting for file lock").
Options: set `rust-analyzer.cargo.targetDir` so the language server builds elsewhere. How to pass that setting to the `rust-analyzer-lsp` plugin of Claude Code is unverified.
Recommendation: verify the plugin's config first; do not rely on it until then.
What is blocked: nothing; only slower builds when both run at once.

---

Problem: how to show «100» on a tray icon (stage 3, FR-2): a narrow font for three digits, or clamp to «99».
Options: narrow font keeps the exact value but may be unreadable at 100% scale; «99» is always readable but loses information.
Recommendation: try the narrow font first with `--dump-icons`, fall back to «99» if unreadable at 100% scale.
What is blocked: nothing before stage 3; decide there and record it in `docs/decisions.md`.

Status of the «100» question (2026-11-24): DEFERRED to stage 4, not closed. Dumps: at 24 and 32 px «100» reads well; at 16 px three glyphs are 5 px wide each, the zeros have a grey middle and the «1» is pressed to the left edge. Decision criterion: readability at 100% scale (16 px) with live values in the tray; if unreadable, clamp to «99» (`format_value` and the AC1 test change together).

Status of the «100» question (2026-11-25): RESOLVED at stage 4. The user checked live values at 100% scale: «100» stays as is, `format_value` is unchanged. Recorded in `docs/decisions.md`.
