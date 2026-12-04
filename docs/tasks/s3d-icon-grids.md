# Stage 3d – Icon grids (FR-2 AC10–AC12 rework)

Status: plan approved by the user's answers to Q-G1…Q-G6 (2026-12-04). T1–T8 done; the preview sheets are approved and the user decided the timer is Flat at all sizes; manual checks are open.

Branch: `feat/icon-grids` from fresh `develop` (PR #22 merged). Source: the user's request of 2026-12-04. Art source of truth: `assets/icons/TrayPulse grids PRO.txt` (the file name has **spaces**; not edited, not renamed; committed unchanged in T1 because the build needs it). Rules reference: `tools/render_grids.py` (Python, reference only, not built, not run in CI; committed in T1; ported one to one, a deviation is a bug unless listed under "Decisions" below).

Goal: the picture/vector renderer of `src/shapes.rs` is replaced by a renderer driven by the pixel grids at 16, 20, 24, 32 px. Kept from PR #22: `icon_style`, menu item «Фигуры», `Look` and the redraw key (`step`, new quantisation), `theme::Tone` / `rising` / `falling` / `percent_level` / `gpu_level`, config keys and thresholds, digits mode, tooltips with exact numbers. Removed in T7: `src/shapes.rs` and its tests, `theme::ShapeColors`, `SHAPES_DARK/LIGHT`, `shape_colors`, the old shape sheets, the 3 : 1 contrast test. No new crates, no new config keys, std only in the renderer, no build script, no PNG in the app (`png` stays a dev-dependency of the example).

Out of scope: new shapes, themes from a folder, formats other than `.txt`, editing the art, anything "after MVP".

Size: about 1300 added / 1200 deleted lines. Two MRs recommended: (1) T1–T6 (no behaviour change, ends with the preview stop), (2) T7–T8 after the look is approved.

## Decisions taken in this plan (go to `docs/decisions.md` in T8)

- Grid sizes and target size: `fit(T)` picks `s ∈ {16,20,24,32}` and integer `k` maximising `s·k ≤ T`, ties go to the larger `s` (32 → 32×1, 48 → 24×2, 64 → 32×2); `T < 16` → `None`. Margin = `(T − s·k) / 2` rounded down, the odd extra pixel goes right/bottom (as the S3C pictures did).
- Status in the app comes from the config thresholds (`rising` / `falling`); a charging mouse is always green (`Ok`) and its fill shows the real level. The 25/50/75 % rule of the PRO header line 34 is used only by the `dump_icons` preview (Q-G3).
- Quantisation exactly as the script (Q-G1): fraction `< 1/6` skip, `< 1/2` → 1/3, `< 5/6` → 2/3, else full; the same for row fill and ring coverage.
- Fill arithmetic is exact integer arithmetic on `level` (0–100) and the row count `n`: `full = level·n / 100`, `rem = level·n % 100`, thresholds compared as `rem·6 < 100`, `rem·2 < 100`, `rem·6 < 500`. Gives the script's result at every sheet level and has no float edge cases in the app. Ring coverage `c/16` is compared the same way (`c·6 < 16`, `c·2 < 16`, `c·6 < 80`).
- Alpha bytes (straight alpha, the script composites over the panel instead): `#` 255, `+` 168, `:` 84, `=` 140, `-` 128, fill coverage 1/3 → 85, 2/3 → 170, 1 → 255, bolt `z` 255. Byte = `(f · 255).round_ties_even()`.
- Colour mixing is `(a·(1−t) + b·t).round_ties_even()` per channel in `f64`, the same operation order as the script (Python `round` is ties-to-even).
- Colour overrides (Q-G2): `[colors.dark]` / `[colors.light]` keys stay `ok`, `warn`, `crit`, `timer`; an override sets only fill `n`, the other eight colours are derived with the script formulas (`h` = n mixed 35 % white, `d` = n mixed 20 % black, `g` = n mixed 15 % white, outline 1..5 = the grey scale mixed with n at 30 %). Defaults for green / yellow / red are exactly the PRO tables; the formula is applied only for overrides (and for the preview-only Shaded timer).
- Redraw key: rows icons → `full·3 + frac_index` of the row fill (equal key ⇒ equal pixels), timer → `level` (0–100, as in S3C; at most one redraw per percent).
- Parsed grids live in `State` (`grids::parse(grids::PRO)?` once in `State::new`, passed by reference to `draw`); a parse error fails start-up like any other `State::new` error (a test guarantees the shipped file parses).
- The example includes `error.rs`, `config.rs`, `theme.rs`, `grids.rs` via `#[path]`, so the preview uses the real colour tables (removes the S3C duplicate palette in `dump_icons.rs`).
- The 3 : 1 contrast test goes with `ShapeColors` (Q-G4): the PRO tables are the source of truth, readability is checked by hand.

## Tasks

### S3D-T1 – Grid parser (FR-2 AC10) – DONE
- **Files**: `src/grids.rs` (new), `src/error.rs`, `src/main.rs` (`mod grids` with `#[cfg_attr(not(test), allow(dead_code))]` on the not-yet-used items), `assets/icons/TrayPulse grids PRO.txt` (added to git unchanged), `tools/render_grids.py` (added to git; only a comment block at the top: reference only, not part of the build, not run in CI, its paths and its dependency on the v5 file belong to the author's environment; its logic is not changed).
- **What**:
  - `pub const PRO: &str = include_str!("../assets/icons/TrayPulse grids PRO.txt");` `pub const SIZES: [u32; 4] = [16, 20, 24, 32];`
  - `#[derive(Debug, Clone, Copy, PartialEq, Eq)] pub enum Icon { Cpu, Ram, Gpu, Mouse, MouseCharging, Timer }` – section names `CPU`, `RAM`, `GPU термометр`, `Мышь обычная`, `Мышь заряжается`, `Таймер`.
  - `pub struct Grid { pub size: u32, pub a: Vec<u8>, pub b: Option<Vec<u8>> }` (row-major `size×size` bytes); `pub struct Grids` (6 icons × 4 sizes); `impl Grids { pub fn get(&self, icon: Icon, size: u32) -> Option<&Grid> }`.
  - `pub fn parse(text: &str) -> Result<Grids, Error>`: lines before the first `===` are the header and ignored; `=== <name> <n>x<n> – сетка А` / `--- <name> <n>x<n> – сетка Б` open a grid; blank lines are skipped; `str::lines()` (CRLF-safe after a git checkout).
  - Errors (`Error::Grid { line: usize, reason: &'static str }`, Display `grid error at line N: reason`): unknown section name or size not in `SIZES`; row count or a row length ≠ header size; A and B of one icon differ in size; unknown symbol (A: `. # + : = - o z`, B: `. 1-5 n h d g z`); class mismatch per cell (outline `#+:=-` ↔ digit `1..5`, `o` ↔ `n h d g`, `z` ↔ `z`, `.` ↔ `.`); duplicate section; any icon/size without A, or a non-timer icon without B (timer B optional; validated the same way if present).
- **Tests** (`fr_2_ac10_*`): `parse(PRO)` succeeds; every `Icon` × `SIZES` has A with `size×size` cells, every non-timer has B; each corruption gives `Err(Error::Grid { .. })` with the right line: a short row, one row too many, header `16x16` with 20 px rows, B one row shorter than A, `x` in A, `q` in B, digit on an `o` cell, `n` on an outline cell, `z` in B over `o`, a missing B for CPU, unknown name. Corruptions are made by editing a copy of `PRO` in the test (string replace on a known line), not by hand-written grids.
- **Done**: check command green; nothing in the app uses it yet.
- **Depends on**: –.

### S3D-T2 – Size selection and placement (FR-2 AC10) – DONE
- **Files**: `src/grids.rs`.
- **What**: `#[derive(Debug, Clone, Copy, PartialEq, Eq)] pub struct Fit { pub s: u32, pub k: u32, pub margin: u32 }`; `pub fn fit(t: u32) -> Option<Fit>` (rule above); `pub fn place(sprite: &[u32], fit: Fit, t: u32) -> Vec<u32>` – nearest-neighbour ×`k`, centred on a transparent `t×t` canvas.
- **Tests**: table for every `T` in 16..=64 → `(s, k, margin)`, at least the user's examples spelled out: 16 → (16,1,0), 17/18/19 → (16,1,0/1/1), 20 → (20,1,0), 28 → (24,1,2), 32 → (32,1,0), 40 → (20,2,0), 48 → (24,2,0), 60 → (20,3,0), 64 → (32,2,0); `fit(15)` and `fit(0)` are `None`; `place` of a 2×2 sprite with `k = 2` in a 5×5 canvas puts each source pixel in a 2×2 block at offset 0, the last row/column stays transparent.
- **Depends on**: T1.

### S3D-T3 – PRO colour tables, paint, overrides (FR-2 AC11) – DONE
- **Files**: `src/theme.rs`, `src/grids.rs` (`Paint` only).
- **What**:
  - `grids.rs`: `#[derive(Debug, Clone, Copy, PartialEq, Eq)] pub struct Paint { pub outline: [u32; 5], pub fill: Option<[u32; 4]>, pub bolt: u32 }` – 0xRRGGBB; outline digit 1..5, fill `n h d g`; `fill: None` = no data (empty silhouette).
  - `theme.rs`: `#[derive(Debug, Clone, Copy, PartialEq, Eq)] pub struct GridColors { pub outline: [[u32; 5]; 4] /* None, Ok, Warn, Crit */, pub fill: [[u32; 4]; 3] /* Ok, Warn, Crit */, pub timer: u32, pub grey: u32, pub bolt: u32 }`; `pub const GRID_DARK` / `GRID_LIGHT` = the PRO header tables (lines 20–32) exactly, timer blue 4DA3FF / 1F6FD1, grey A8A8A8 / 666666, bolt F2F2F2 / 1F1F1F.
  - `pub fn mix(a: u32, b: u32, t: f64) -> u32` (rule above); `pub fn derive(n: u32, none: [u32; 5]) -> ([u32; 5], [u32; 4])` – the script formulas (outline `mix(none_i, n, 0.3)`, fill `n`, `h = mix(n, white, 0.35)`, `d = mix(n, black, 0.2)`, `g = mix(n, white, 0.15)`).
  - `impl GridColors { pub fn paint(&self, tone: Tone, flat: bool) -> Paint }`: Shaded = the table row of the tone (`Tone::Timer` Shaded = `derive(timer, outline[None])`, used by the preview only); Flat = all five outline entries `grey` (tone `None`) or `mix(grey, n_tone, 0.25)`, fill `Some([n_tone; 4])` or `None` (`n_tone` = fill `n` of the tone, `timer` for `Tone::Timer`); bolt always `bolt`.
  - `pub fn grid_colors(light: Option<u32>, dark_over: &config::Palette, light_over: &config::Palette) -> GridColors` – theme rule as `text_color` (unknown = dark); a `Some` override of `ok` / `warn` / `crit` replaces that status's `fill` and `outline` rows with `derive(over, outline[None])`; `timer` replaces `timer`. No override = the PRO tables untouched.
  - `ShapeColors` and friends stay until T7 (the app still uses them).
- **Tests**: `GRID_DARK` / `GRID_LIGHT` equal the hex values of the PRO header, read from `grids::PRO` lines 20–32 in the test (source-of-truth check, catches drift); `mix(0xA8A8A8, 0x3CC15A, 0.25) == 0x8DAE94` (blue channel 148.5 → 148, ties to even); `derive(0x4DA3FF, GRID_DARK.outline[0])` equals the script's blue table (values computed once with the script formulas, written as literals); `paint(None, false).fill == None` and outline = the grey row; `paint(Timer, true)` outline all `mix(grey, timer, 0.25)`, fill `[timer; 4]`; `paint(Crit, true)` uses fill `n` of red; no overrides → `grid_colors` equals `GRID_DARK` / `GRID_LIGHT`; an override of `ok` changes `fill[Ok]` and `outline[Ok]` to `derive(..)` only for its theme and leaves `Warn` / `Crit` as in the PRO table; a `timer` override changes `timer` only.
- **Depends on**: T1.

### S3D-T4 – Sprite: Shaded row fill (FR-2 AC10, AC12) – DONE
- **Files**: `src/grids.rs`.
- **What**: `pub fn sprite(grid: &Grid, ring: bool, level: u8, paint: &Paint) -> Vec<u32>` (`s×s` ARGB, straight alpha) for `ring = false`: outline cells → `paint.outline[digit − 1]` with the symbol alpha (no B → digit 3, as the script); `o` rows: rows that contain `o`, filled bottom-up per the integer rule (fraction `< 1/6` skip, `< 1/2` → 1/3, `< 5/6` → 2/3, else the row is full and counts as a whole row), every `o` of the topmost filled row painted as `h`, other `o` by its B letter (no B → `n`), unfilled `o` transparent; `paint.fill == None` → no fill at all; `z` → `paint.bolt`, opaque, at any level and status; `.` transparent. `pub fn step(grid: &Grid, ring: bool, level: u8) -> u16` (rows part: `full·3 + frac_index`).
- **Tests**: CPU 16 (10 `o` rows): level 25 → x = 2.5 → rows 11–12 full, row 10 alpha 170 (2/3) and painted `h`; boundaries on the same grid: level 21 (x = 2.1, < 1/6) → row 10 empty, level 22 (x = 2.2) → 1/3 (85), level 24 (x = 2.4, < 1/2) → 1/3, level 25 (= 1/2) → 2/3, level 28 (x = 2.8, < 5/6) → 2/3, level 29 (x = 2.9, ≥ 5/6) → row 10 full (255), `step` of 29 equals `step` of 30; level 50 → rows 8–12 filled alpha 255, row 8 cells are `h`, rows 3–7 transparent at `o` cells; level 0 → no `o` pixel; level 100 → every `o` filled, top `o` row `h`; outline pixel alphas are exactly 255/168/84/140/128 by symbol (24 px grid for `-`); no-data paint → every `o` transparent, outline uses the grey row; charging mouse 16: `z` pixels equal the bolt colour at level 0 and 100 and with no data; `step` monotone over 0–100 for every non-timer icon and size, equal `step` ⇒ equal `sprite`.
- **Depends on**: T1, T3.

### S3D-T5 – Timer ring, Flat, public `render` (FR-2 AC10) – DONE
- **Files**: `src/grids.rs`.
- **What**: `ring = true` in `sprite`: per `o` cell, coverage `c/16` = share of 4×4 sub-samples with `atan2(px, −py)` (clockwise from 12, wrapped to `[0, 2π)`) `/ 2π < level / 100`, centre `size / 2`, then the same quantisation as the script (`c/16 < 1/6` skip, `< 1/2` → 1/3, `< 5/6` → 2/3, else full); no top-row `h` for the ring; `step` for the ring = `level`. Coverage counting is a separate pure `fn ring_cover(size, x, y, level) -> u8` (0..=16) so the boundaries are testable. `pub fn render(grids: &Grids, icon: Icon, t: u32, level: u8, paint: &Paint) -> Option<Vec<u32>>` = `fit` → `get(icon, s)` → `sprite(.., ring = icon == Timer, ..)` → `place`; `None` only when `t < 16`. The user's signature `(grids, size, level, status, theme, style)` maps to `render(grids, icon, t, level, &colors.paint(tone, flat))`.
- **Tests**: quantisation of coverage at the boundaries: `c` = 2 (< 1/6) → skip, 3 → 1/3, 7 (< 1/2) → 1/3, 8 (= 1/2) → 2/3, 13 (< 5/6) → 2/3, 14 → full (alpha 0/85/85/170/170/255); timer 16, level 25: `o` cell (10,1) filled, (5,1) transparent; level 100 all `o` filled; level 0 none; filled `o` count monotone in level for 16/20/24/32; Flat paint gives one line colour for all outline symbols (only alpha differs) and one fill colour; `render` at `t` = 16, 28, 40, 64 has `t×t` pixels, a transparent margin per `fit` and equals `place(sprite(..))`; `render(.., 15, ..) == None`; deterministic.
- **Depends on**: T2, T4.

### S3D-T6 – Preview sheets, then STOP (FR-2 AC12) – DONE (sheets approved by the user)
- **Files**: `examples/dump_icons.rs`.
- **What**: `#[path]` modules `error`, `config`, `theme`, `grids` added, `mod shapes`, the local `Palette`/`DARK`/`LIGHT`/`tone`/old `shapes_sheets` removed. Sheets `target/icons/grids-<s>-<dark|light>.png` and `…-x8.png` for `s` = 16, 20, 24, 32: panel 202020 / F0F0F0; rows CPU, RAM, GPU, mouse, charging mouse (Shaded), timer Shaded, timer Flat; columns no data, 25, 50, 75, 100. Tones by the PRO header rule (preview only): load 25/50 % green, 75 % yellow, 100 % red; mouse 25 % red, 50 % yellow, 75/100 % green; timer `Tone::Timer`; no data `Tone::None`. x1 at grid size and an x8 nearest copy. Digit and font sheets unchanged.
- **Tests**: none new (example); `cargo run --example dump_icons` writes the 16 files; check command green.
- **Done note**: also writes `grids-placed-<dark|light>[-x8].png` (T = 28, 40, 48; CPU and Flat timer at 50 %) and checks that every written grid file is non-empty. The user approved the sheets; the timer is Flat at all sizes.
- **Stop**: show the sheets to the user (especially the 24/32 Flat timer and the 16 px grids). Nothing is wired before the user approves. A 16 px grid that looks wrong is reported, the art is never edited.
- **Depends on**: T3, T5.

### S3D-T7 – Wire grids into the app, remove the old renderer (FR-2 AC9–AC12) – DONE (Private Bytes and idle CPU on a release build still to be measured)
- **Files**: `src/app.rs`, `src/main.rs`, `src/theme.rs`, `src/text.rs`, `src/error.rs`, `src/shapes.rs` (deleted).
- **What**:
  - `app.rs`: `Style.shapes: ShapeColors` → `Style.colors: theme::GridColors` (`current_style` uses `grid_colors`); `State.grids: grids::Grids` parsed in `State::new`; `fn kind` → `fn icon(m: Metric, charging: bool) -> grids::Icon` (charging mouse → `MouseCharging`); `draw(metric, text, look, style, grids: &Grids)`: shapes = `grids::render(grids, icon, t, look.level, &style.colors.paint(look.tone, metric == Metric::Timer))`, `None` → `Error::Icon(text::ICON_TOO_SMALL)`, then `render::icon_from_pixels`; `update_look_to` redraw key = `grids::step` of the slot's grid at `fit(size).s` (plus tone and charging, unchanged); `render_all`, `readd`, `restyle_to` pass `&self.grids`. Charging mouse: tone stays `Ok` from `falling`, level is the real battery percent.
  - `error.rs`: `Icon(&'static str)` variant (Display `icon error: …`). `text.rs`: `pub const ICON_TOO_SMALL: &str = "Значок меньше 16 пикселей";`.
  - Removed: `src/shapes.rs`, `mod shapes`, `theme::ShapeColors`, `SHAPES_DARK/LIGHT`, `shape_colors`, `ShapeColors::fill`, their tests (`fr_2_ac11_fill_per_tone`, `fr_2_ac11_overrides_replace_given_fields_for_their_theme`, `fr_2_ac11_contrast_against_panel` – deletion approved, Q-G4), every `allow(dead_code)` added in T1–T5.
- **Tests** (adapted, not weakened): `fr_2_ac12_shapes_redraw_only_when_the_step_changes` (CPU 16: 50 → 51 same key, no apply; 100 redraws); `fr_2_ac12_tone_and_charging_changes_redraw_once`; `fr_2_ac9_slot_pixels_equal_the_shape` compares with `grids::render(.., paint(Crit, false))`; `fr_2_ac9_icon_style_change_redraws_every_visible_slot_once`; `fr_2_ac3_no_gdi_leak_over_10000_shape_icons` at 16 and 32 (and 40, a ×2 size); `s3c_t10_running_countdown_redraws_once_per_ring_step` uses `grids::step`; `fr_5_ac6_s3c_t10_stopped_timer_is_not_redrawn`; `fr_2_ac11_theme_change_recolours_a_warn_slot` swaps `GRID_DARK`/`GRID_LIGHT`; new: a charging mouse slot at 15 % uses the `MouseCharging` grid, is green (`Ok` paint) and its fill equals level 15 (pixels equal `render(MouseCharging, .., 15, paint(Ok, false))`); a 15 px `Style` in shapes mode gives `Err(Error::Icon(_))`; the timer slot is drawn Flat (pixels equal `render` with `paint(Timer, true)`). Digit tests untouched.
- **Done**: tray shows grid icons; check command green; Private Bytes and idle CPU measured once on a release build (numbers into decisions).
- **Depends on**: T6 approved.

### S3D-T8 – SPEC and decisions – DONE
- **Files**: `docs/SPEC.md`, `docs/decisions.md`.
- **What**: FR-2 AC10 rewritten: `grids::render` (pure, std only) draws from `assets/icons/TrayPulse grids PRO.txt`, parsed once at start-up (parser errors listed), grids 16/20/24/32, Shaded (A + B, outline digits 1..5, fill `n h d g`, top filled row `h`) for CPU, RAM, GPU, mouse, charging mouse, Flat (A only) for the timer, row fill and ring quantisation (`< 1/6`, `< 1/2`, `< 5/6`), size table (`fit`, nearest ×k, centred, `< 16` error «Значок меньше 16 пикселей»); AC11: outline colour per status from the PRO tables (no longer a neutral grey), no data = empty grey silhouette with no fill (the always-filled GPU bulb is gone), bolt in the theme colour, timer blue, charging mouse green with the real level, overrides set fill `n` and derive the rest (no new keys), the contrast floor is replaced by the hand check; AC12: sheet names `grids-<s>-<theme>[-x8].png`, rows and columns as T6, leak test for both modes; §9 row «3d. Icon grids | FR-2 AC10–AC13». Decisions: «grids replace the vector and picture drawing of PR #22; the art is a .txt file and the source of truth» plus one line per item of "Decisions taken in this plan".
- **Tests**: none (docs); check command green.
- **Depends on**: T7.

## Check by hand (user; the stage is not closed without confirmation)
- [ ] Real tray at 100 / 125 / 150 / 175 % (16 / 20 / 24 / 28 px) on the dark and the light panel, looked at through the screen magnifier: crisp, no fringe, statuses readable
- [ ] Flat timer at 24 and 32 px (150 % and 200 %): ring fills clockwise from 12, colour blue, stopped/paused does not move
- [ ] Light yellow (`D4A200` fill) is readable on the light panel
- [ ] Charging mouse shows the bolt, is green and fills to the real level; no data shows the empty grey silhouette
- [ ] «Фигуры» still switches modes without restart
- [ ] No growth of GDI objects and Private Bytes over one hour (Task Manager columns)
- [ ] Idle CPU < 0.5 % and Private Bytes ≤ 10 MB measured on a release build (numbers into decisions)

## Questions (all RESOLVED by the user, 2026-12-04)

**Q-G1 – Quantisation boundaries – RESOLVED**: exactly as the script: `< 1/6` skip, `< 1/2` → 1/3, `< 5/6` → 2/3, else full. T4/T5 tests include the boundaries and CPU 16 at level 25 → x = 2.5 → 2/3.

**Q-G2 – Colour overrides – RESOLVED, option (a)**: a config override sets only fill `n`; the other eight colours are derived with the script formulas (`h` = n mixed 35 % white, `d` = n mixed 20 % black, `g` = n mixed 15 % white, outline 1..5 = grey scale mixed with n at 30 %). Defaults for green / yellow / red come exactly from the PRO tables; the formula is applied only for overrides. No new config keys.

**Q-G3 – Preview status rule – RESOLVED, option (a)**: the 25/50/75 % header rule only in the `dump_icons` preview; the app uses the config thresholds; a charging mouse is always green and its fill shows the real level.

**Q-G4 – Contrast test – RESOLVED, option (a)**: the 3 : 1 contrast test is deleted together with `ShapeColors` in T7; readability of light yellow on the light panel is in the manual check list.

**Q-G5 – Committing the art and the script – RESOLVED, option (b)**: `tools/render_grids.py` is committed in T1 as reference only, with a comment at the top: not part of the build, not run in CI, its paths and its dependency on the v5 file belong to the author's environment; its logic is not changed.

**Q-G6 – Russian text for `T < 16` – RESOLVED**: «Значок меньше 16 пикселей» in `text.rs`.

## Risks
- 16 px grids at 100 %: the 33 % `:` and 55 % `=` pixels may read as fringe on the light panel; only the tray check shows it. Reported, never fixed in the art.
- Odd margins (17, 19, 21, 23, 25 … px) put the sprite 1 px left/up of centre; such sizes do not occur at the standard scales (16/20/24/28/32/40/48).
- `State::new` now fails if the shipped grids do not parse; covered by the `parse(PRO)` test in CI.
- MR size: both MRs exceed 400–500 changed lines (MR2 is mostly deletions).
