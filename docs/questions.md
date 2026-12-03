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

---

Q-PF1 – `examples/make_ico.rs` draws letters «TP» (pixel font)
Problem: it calls `render::pixels("TP", ...)`; the pixel font has only digits and «–», and no GDI text path may stay. `assets/app.ico` is already committed and the build never regenerates it.
Options:
- (a) Delete `make_ico.rs` (the ico stays as is). Pro: nothing to maintain. Con: the ico is no longer reproducible.
- (b) Keep it with its own tiny letter bitmaps for T and P inside the example. Pro: reproducible. Con: ~30 lines of example-only code.
- (c) Add T and P to `font.rs`. Con: breaks "digits and dash only".
Recommendation: (a).
What is blocked: S3B-T3 only.

Q-PF2 – SPEC edit
Problem: FR-2 AC2 (`font_height`), AC4 (sizes 16/24/32) and AC6 (GDI `ANTIALIASED_QUALITY`, alpha from brightness) describe the old design. This is a change of a requirement.
Recommendation: in S3B-T3 rewrite AC2 to "`layout` fits «0»…«199» and «–» into every size", AC4 to the sizes 16/20/24/28/32 plus the font sheet, AC6 to "pixel font, alpha 0 or 255, no GDI font; DIB and `CreateIconIndirect` stay". The «100» decision in `decisions.md` gets a follow-up line (narrow `1`, no condensing).
What is blocked: nothing before S3B-T3.

Q-PF3 – Sizes outside the table
Problem: the task says "largest set ≤ size × 2, centred"; a set ≤ size × 2 can be wider than the icon.
Recommendation: read it as "largest set ≤ size, centred" (e.g. 36 → 32 set, 44 → 40 = 20 × 2 if a multiple exists, else 32). Sizes below 16 stay an error, as `pixels("1", 0, ..)` is today.
What is blocked: S3B-T1 layout selection.

Q-PF4 – Value that does not fit
Problem: a 3-char string not starting with «1» (e.g. GPU 200 °C, or any bug) is wider than the canvas with wide glyphs.
Recommendation: `debug_assert!` in debug; in release draw it anyway and clip at the canvas edge, never panic.
What is blocked: nothing; a default is fine.

Resolved for the pixel font (2026-12-03, by the user): Q-PF1 `make_ico.rs` is deleted, `assets/app.ico` stays until a logo exists. Q-PF2 FR-2 AC2/AC4/AC6 are rewritten (pixel font, no anti-aliasing, sets 16/20/24/28/32, «100» and «199» fit). Q-PF3 size choice: among all `set × k` (k ≥ 1, ≤ icon size) the largest, on a tie k = 1, centred; 36 → 32, 40 → 20×2, 48 → 24×2, 64 → 32×2; < 16 is an error. Q-PF4 a value that does not fit shows «–» on the icon, the real value stays in the tooltip; `debug_assert!` in debug, no panic in release. The code and SPEC edits for Q-PF1/2 land in S3B-T3.

---

Q-SC – Status colours on the icons (new requirement, not in SPEC)
Problem: the request: digits keep the theme colour while all is fine and turn orange/red when attention is needed (CPU above 90 %, GPU above 80 °C, mouse below 20 %; charging stays green; optionally the Windows accent colour for the timer). SPEC has no such requirement, so scope and numbers must be decided before any code. Open points:
1. Red thresholds: the request gives only the orange ones for CPU and GPU. RAM is not mentioned. Mouse has red only.
2. Where the numbers live: SPEC says tunables are configuration, so thresholds go to `config.toml` (new keys). Colours themselves stay constants in `theme.rs` next to `CHARGE_*`, in light/dark pairs so they stay readable on both panels.
3. Mouse charging and below 20 % at once.
4. Timer accent colour: `AccentColor` in the registry is undocumented like `SystemUsesLightTheme`; the accent can be too dark on a dark panel, and a constant accent carries no "attention" meaning.
5. Flicker at a threshold (CPU jumps 89 ↔ 91 every second).
Options (pros/cons):
- 1: (a) CPU orange > 90, red > 95; GPU orange > 80, red > 90; mouse red < 20; RAM untouched. Pro: exactly the request plus one sensible red step, no invention for RAM. (b) also RAM like CPU. Con: not asked.
- 3: charging wins (green). Pro: a docked mouse is not an alarm. Con: none visible.
- 4: (a) skip the timer accent. Pro: no undocumented read, no contrast risk. (b) accent only while the timer runs, with a luminance check against the panel. Con: extra code and a heuristic.
- 5: (a) no hysteresis, colour follows each sample; an icon is redrawn only when text or colour changes. Pro: simple, nothing to tune. (b) 2-point hysteresis. Con: one more tunable.
Recommendation: 1a, config keys `cpu_warn`/`cpu_crit`, `gpu_warn`/`gpu_crit`, `mouse_low` with those defaults and clamping; colours as constants; 3 charging wins; 4a; 5a. Add SPEC FR-11 "Status colours" (threshold function pure and tested, colour pairs, config keys in §5, manual check on both themes) as a separate branch `feat/fr-11-status-colors`, plan in `docs/tasks/s11-fr-11.md`, after you approve.
What is blocked: SPEC edit, the plan and all code.

Status of Q-SC (2026-12-03): RESOLVED, the user accepted all recommendations (1a, config keys, charging wins, no timer accent, no hysteresis). SPEC FR-11 and `docs/tasks/s14-fr-11.md` written.
