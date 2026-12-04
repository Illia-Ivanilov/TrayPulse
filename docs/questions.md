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

Q-SH1 – New icon mode «shapes» and key `icon_style` (not in SPEC)
Problem: FR-2 describes only digits drawn with the pixel font. The request adds a second mode: a metric silhouette that fills bottom-up, coloured by thresholds; `digits` stays as the fallback. That changes FR-2 (scope), §5 (config) and the menu (SPEC §3 lists CPU, RAM, autostart, exit).
Options:
- (a) FR-2 gets AC9–AC12 for shapes, config `icon_style = "shapes" | "digits"` (default `shapes`, unknown value = default plus one WARN line), one menu item «Фигуры» (checkbox: checked = shapes) that redraws every icon at once. Pro: smallest change. Con: none seen.
- (b) New requirement FR-12. Pro: FR-2 stays clean. Con: icon sizes, theme and leak rules are duplicated.
Recommendation: (a). Stage name «3c» (`docs/tasks/s3c-shapes.md`, tasks `S3C-T<n>`).
What is blocked: the SPEC edit and all code.

Q-SH2 – Overlap with FR-11 (status colours, branch `feat/fr-11-status-colors`, S14-T1 not merged)
Problem: FR-11 and Q-SC already decided: thresholds `cpu_warn/crit`, `gpu_warn/crit`, `mouse_low` in config; colours are constants in `theme.rs`; orange/red, not yellow; RAM not coloured; no timer accent; theme colour while all is fine. The request now wants green/yellow/red for CPU, RAM, GPU, inverted for the mouse, blue timer, and «thresholds and colours only in config.rs». Two things collide: the colour scheme (RAM, yellow, blue timer) and where colours live (FR-11: `theme.rs`; request: config). Also the branch base: the request says «from fresh develop», but S14-T1 (config keys) lives only on the FR-11 branch and touches the same `config.rs`.
Options:
- (a) Shapes reuse the FR-11 keys (`*_warn` = yellow, `*_crit` = red) and add `ram_warn`, `ram_crit`, `mouse_warn` (yellow below it, default 40), `gpu_scale_min`/`gpu_scale_max` (30/90, the level range), and `[colors.dark]` / `[colors.light]` tables (`ok`, `warn`, `crit`, `timer`, as `"#RRGGBB"`, defaults in `config.rs`, clamped/validated, bad value = default plus WARN). Digits mode keeps FR-11 as specified (orange/red constants in `theme.rs`, theme colour when fine). Pro: one set of thresholds. Con: two colour sources until FR-11 is reworked.
- (b) Shapes get their own keys (`shape_cpu_warn`, …). Pro: independent of FR-11. Con: two sets of numbers that must agree.
- (c) Drop FR-11 and let shapes replace it. Con: digits mode loses status colours; the user accepted FR-11 on 2026-12-03.
Branch: (1) merge FR-11 into `develop` first, then branch from it (clean, needs your merge); (2) branch `feat/shape-icons` from `develop` and cherry-pick `e00c57d` (S14-T1) as the first commit (works now, but the merge of the FR-11 branch later conflicts in `config.rs`/SPEC, resolved by hand); (3) branch from `feat/fr-11-status-colors` (stacked PR, base changes after merge).
Recommendation: (a) and branch (1): merge the FR-11 branch first; until then I work on `feat/shape-icons` made from `develop` and add the config keys only after the merge. T3–T7 (art, vector, sheets) need no config, so they can start right away. The colour set per theme: 4 colours × 2 themes, contrast ≥ 3 : 1 against `#202020` / `#F3F3F3` is tested like FR-11 AC3 (yellow and green are weak on the light panel, so the light pair is darker).
What is blocked: T1, T2 and the wiring (T8).

Q-SH3 – What «level» means per metric
Problem: the filling needs a 0–100 level and a rule for «no value».
Options / Recommendation (take all unless you object):
- CPU, RAM: the percent. Mouse: the battery percent. GPU: `(t − gpu_scale_min) / (gpu_scale_max − gpu_scale_min)` clamped to 0–100 (30..90 °C from config).
- Timer: countdown ring shrinks from full to empty (remaining / total); stopwatch ring grows over `stopwatch_ring_min` minutes (default 60, config) and wraps, since a stopwatch has no total. Stopped or paused: the current state is drawn, not redrawn each second (FR-5 AC6 stays).
- No value (`None`, mouse asleep, dongle lost): level 0 in the track colour only, no status colour (like «–» in digits).
- Charging mouse: green fill plus a bolt (vector sizes); at 16/20 px only the green.
- A redraw happens when the picture changes: whole-row filling at 16/20 px (so mostly not every percent), the integer percent at vector sizes.
What is blocked: T2, T5–T6.

Q-SH4 – Icon sizes between the pictures
Problem: pictures exist only for 16 and 20, vector code for «24 and above»; Windows can ask for 17–19 and 21–23 (e.g. 125% = 20, 150% = 24, but custom scaling gives others). Nothing may be scaled by Windows or by us.
Recommendation: size 16 → picture 16, 20 → picture 20, 17–19 → picture 16 centred on the size canvas, 21–23 → picture 20 centred, ≥ 24 → vector for the exact size, < 16 an error as in `font.rs`. Centred means whole-pixel offsets, so edges stay sharp.
What is blocked: T3, T4 (`shape` signature), T8.

Q-SH5 – 24 px: vector or picture
Recommendation: the sheets (T7) contain both variants at 24 px (`shapes-sheet-24-*` vector, `shapes-sheet-24-pic-*` picture from the 20 px art centred is not the same thing, so the picture is drawn separately); you pick, the other is dropped. This is the stop point you asked for.
What is blocked: nothing before T7; the choice decides whether a 24 px art set is kept.

Q-SH6 – Leftovers from the request
- `examples/make_ico.rs` was deleted in S3B-T3 (Q-PF1). Nothing to adapt; `dump_icons.rs` is extended, `shapes.rs` is included there with `#[path]` like `render.rs`.
- `shapes.rs` has no WinAPI, so it hands `Vec<u32>` to `render::icon_from_pixels`; GDI code stays in `render.rs`.
- The «check by hand» list goes to the end of the task file and the final report.

Status of Q-SH1…Q-SH5 (2026-12-04): RESOLVED, the user accepted all recommendations with these changes. Q-SH2: the new request supersedes FR-11 for shapes (green/yellow/red, RAM coloured, blue timer); colour defaults are constants in `theme.rs`, `[colors.dark]` / `[colors.light]` in the config are an optional override (no table = constants); defaults RAM warn 60 / crit 85, mouse yellow at ≤ 40 %, red at ≤ 20 % (inclusive, unlike FR-11 «strictly less»; shapes use the inclusive rule), CPU and GPU keep the FR-11 defaults; digits mode stays as FR-11. Branch: FR-11 is merged into `develop` first; T3–T7 (no config) are done before that. Q-SH3: GPU level outside the scale is clamped to its ends. Q-SH5: the 24 px sheet shows both variants, labelled; the «picture» variant at 24 px is the 20 px picture centred (own 24 px art is drawn only if the user picks pictures).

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
