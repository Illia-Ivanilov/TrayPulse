# Stage 3c – Shape icons (FR-2 extension)

Branch: `feat/shape-icons` (from `develop`, S3B merged). Source: the request of 2026-12-04, `docs/questions.md` Q-SH1…Q-SH6. Answers (2026-12-04): all accepted, see the end of Q-SH in `docs/questions.md`. Order: T3–T7 first (no config), then T7 stop, then merge of FR-11 into `develop`, then T1, T2, T8–T12. Mouse thresholds for shapes are inclusive (≤ `mouse_warn` yellow, ≤ `mouse_low` red); rising metrics keep the FR-11 rule (strictly above `*_warn` yellow, strictly above `*_crit` red). Digits mode (`font.rs`, `render::pixels`, its colours) is not touched.

Out of scope: letters or digits on silhouettes, animation, hysteresis, a settings window, new crates, FR-11 tones for digits (stage 14).

Size: about 1200 changed lines; two MRs if needed: (1) T3–T7 with the preview (no behaviour change in the app), (2) T1, T2, T8–T12.

Status: T1, T2, T3–T10 done (look approved by the user, 24 px uses the vector drawing). T11 and T12 done. The former T8 (wiring) is split into T8–T11, the former T9 (docs) is now T12.

Rule for every remaining task: from T8 on `Config::default().icon_style` is `Shapes`, so existing `app.rs` tests that check digit pixels or digit redraw counts build their state with a `digits()` config helper (`icon_style: IconStyle::Digits`); new shape tests use the default.

## Tasks

### S3C-T1 – Config: `icon_style` and shape tunables (after Q-SH1, Q-SH2) – DONE (3bc0e68)
- **Files**: `src/config.rs`.
- **What**: `enum IconStyle { Shapes, Digits }` (serde lower-case, default `Shapes`); a value that is not one of the two names falls back to the default and logs one WARN line (custom deserialiser, a wrong-typed value stays a corrupt file); `ram_warn`/`ram_crit`, `mouse_warn`, `gpu_scale_min`/`gpu_scale_max`, `stopwatch_ring_min`, `[colors.dark]`/`[colors.light]` with `ok`/`warn`/`crit`/`timer` (`config::Palette`, `Option<u32>` each); defaults, ranges, clamping.
- **Tests**: defaults; `icon_style` parsing; unknown value gives the default and a log line; partial file; round trip; clamping (`gpu_scale_min < gpu_scale_max`, `crit ≥ warn`); a bad colour string gives the default.

### S3C-T3 – `shapes.rs`: pictures at 16 px and filling by rows – DONE
- **Files**: `src/shapes.rs` (std only), `src/main.rs` (`mod shapes`).
- **What**: `Kind { Cpu, Ram, Gpu, Mouse, Timer }`, `Style` (fill, track, outline colours), `shape(kind, level, size, style) -> Vec<u32>` (ARGB, straight alpha, alpha 0 or 255 for pictures); picture tables `#` outline / `o` inner / `.` empty for CPU (10×10 chip, 4 pins per side at 4, 6, 9, 11, 8 inner rows), RAM (14×8, contacts at 2, 4, 6, 9, 11, 13, 6 inner rows), GPU thermometer (base 4 bulb rows), mouse (8×14, 11 inner rows), timer ring (radius 6, thickness 2, clockwise arc from 12 o'clock); `filled = round(base + level × (N − base))`; sizes 17–19 centre the 16 picture (Q-SH4).
- **Tests**: every picture has the right height and row width and only `#`, `o`, `.`; inner rows of every glyph are not empty; `filled` is monotone in `level` and hits `base` and `N`; outline is exactly 1 px; alpha is 0 or 255.

### S3C-T4 – 20 px pictures – DONE
- **Files**: `src/shapes.rs`.
- **What**: the same five pictures, a little more detailed; sizes 21–23 centre them.
- **Tests**: the T3 test set runs over both sizes.

### S3C-T5 – Vector primitives, CPU and RAM – DONE
- **Files**: `src/shapes.rs`.
- **What**: signed distance for rounded rectangle, circle, ring arc; `coverage = clamp(0.5 − d, 0, 1)`; «over» compositing in straight alpha; layers track → fill by level → outline (≈ 6 % of the size, fill inset from the outline); one `Vec<u32>` per icon, no allocation in the pixel loop. CPU: rounded body, inner die with a cut corner, 4–5 pins per side, fill rises inside the die. RAM: board with four chips, key notch at the bottom, gold contacts, fill in the chips. Exact size, never scaled.
- **Tests**: buffer `size × size`; level 0 differs from level 100; alpha within 0–255 (by construction); corner pixel transparent; deterministic; sizes 24, 28, 32, 36, 40, 48, 64 and an odd one (e.g. 30).

### S3C-T6 – Vector GPU, mouse, timer – DONE
- **Files**: `src/shapes.rs`.
- **What**: thermometer (stem and bulb, 2–3 scale ticks at larger sizes), ergonomic mouse body with button split, scroll-wheel slot at larger sizes, charging bolt over the fill; timer ring (shrinking or growing) with a dot at the arc end at larger sizes. No digits or letters.
- **Tests**: same set as T5 for the three kinds; the bolt changes pixels only when charging; timer arc grows monotonically with level.

### S3C-T7 – Preview sheets, then STOP – DONE (look confirmed, 24 px vector)
- **Files**: `examples/dump_icons.rs`.
- **What**: `target/icons/shapes-sheet-<size>-{dark,light}.png` for 16, 20, 24, 28, 32, 40, 48, 64: five icons at levels 0, 25, 50, 75, 100 in threshold colours on black and white, plus an x8 nearest copy; 24 px also as picture variant (Q-SH5).
- **Stop**: show the sheets to the user; nothing is wired into the app before the look is confirmed.

### S3C-T2 – Levels, tones and shape colours, pure (FR-2 AC11) – DONE
- **Files**: `src/theme.rs`.
- **What**:
  - `#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)] pub enum Tone { #[default] None, Ok, Warn, Crit, Timer }` – `None` = no value (no status colour).
  - `pub fn rising(v: Option<u32>, warn: u32, crit: u32) -> Tone` – `None` → `None`; `> crit` → `Crit`; `> warn` → `Warn`; else `Ok`.
  - `pub fn falling(v: Option<u32>, warn: u32, low: u32, charging: bool) -> Tone` – `None` → `None`; charging → `Ok`; `<= low` → `Crit`; `<= warn` → `Warn`; else `Ok`.
  - `pub fn percent_level(v: Option<u32>) -> u8` – `min(100)`, `None` → 0.
  - `pub fn gpu_level(t: Option<u32>, min: u32, max: u32) -> u8` – `(t − min) × 100 / (max − min)` rounded, clamped to 0–100; `None` → 0 (`min < max` is guaranteed by `Config::clamped`).
  - `#[derive(Debug, Clone, Copy, PartialEq, Eq)] pub struct ShapeColors { ok, warn, crit, timer, outline, track, accent: u32 }` and consts `SHAPES_DARK` / `SHAPES_LIGHT` with exactly the approved values from `examples/dump_icons.rs` `DARK` / `LIGHT` (green, yellow, red, blue, dimmed outline, track `0x40……`, gold).
  - `pub fn shape_colors(light: Option<u32>, dark_over: &config::Palette, light_over: &config::Palette) -> ShapeColors` – theme rule as `text_color` (unknown = dark); each `Some` field of the theme's palette replaces `ok`/`warn`/`crit`/`timer`.
  - `impl ShapeColors { pub fn fill(&self, tone: Tone) -> u32 }` – `None` → `outline` (the GPU bulb, always filled, stays neutral grey instead of a status colour).
- **Tests** (`fr_2_ac11_*`): `rising` at warn −1 / 0 / +1 and crit −1 / 0 / +1 (CPU 90/95, RAM 60/85, GPU 80/90); `falling` at 41/40/39 and 21/20/19, charging at 5 is `Ok`; `None` → `Tone::None` for both; `gpu_level` at 29/30/60/90/91 and `None`; `percent_level(Some(150))` = 100; `fill` per tone; overrides replace only the given fields and only for their theme; contrast ≥ 3 : 1 of `ok`/`warn`/`crit`/`timer`/`outline` against `#202020` (dark) and `#F3F3F3` (light), relative-luminance formula in the test.
- **Done**: check command green; nothing calls it yet (`#[cfg_attr(not(test), allow(dead_code))]` on the new items until T8/T9).
- **Depends on**: T1.

### S3C-T8 – Draw slots as shapes or digits; redraw key (FR-2 AC9 part, AC12) – DONE
- **Files**: `src/shapes.rs`, `src/app.rs`, `src/main.rs` (drop `#[allow(dead_code)]` on `mod shapes` if clippy allows; otherwise narrow it to the preview-only items).
- **What**:
  - `shapes.rs`: `pub fn step(kind: Kind, level: u8, size: u32) -> u8` – the part of `level` that changes pixels: `filled_rows` of the picture for sizes 16–23 (not the timer), `level.min(100)` otherwise.
  - `app.rs`: `#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)] pub struct Look { pub level: u8, pub tone: theme::Tone, pub charging: bool }`; `Slot.charging` becomes `Slot.look: Look`. `Style` gets `icon_style: config::IconStyle` and `shapes: theme::ShapeColors`. `pub fn current_style(config: &Config) -> Style` (callers: `State::new`, `restyle`, `readd`). `fn kind(m: Metric) -> shapes::Kind`. `fn draw(metric, text: &str, look: Look, style: Style) -> Result<OwnedIcon, Error>`: digits = `render::icon(text, size, slot_color(look.charging))` as today; shapes = `shapes::shape(kind, look.level, size, &shapes::Style { fill: style.shapes.fill(look.tone), outline, track, accent, charging })` → `render::icon_from_pixels` (a `None` from `shape` is `E_INVALIDARG`, like `render::pixels`). `update_colored_to(.., charging: bool, ..)` becomes `update_look_to(metric, text, tip, look: Look, apply)`; redraw when digits: text or `charging` changed; shapes: `step` or `tone` or `charging` changed; the new `look` is stored either way. `update_to` passes `Look::default()`; `mouse_to` passes `Look { charging, ..Default }`; `render_all` uses `draw`.
- **Tests**: `step` is monotone and equal steps give equal `shape` pixels (all kinds, sizes 16, 19, 20, 23, 24, 32, levels 0–100); in shapes mode CPU 50 → 51 at 16 px: no redraw, no apply, a level that changes the filled rows: one redraw; tone change at the same level: one redraw; charging change: one redraw; a slot's pixels equal `shapes::shape(..)` with `fill(tone)`; a `Style` that differs only in `icon_style` redraws every visible slot once (`restyle_to`); AC3/AC12 leak test: 10 000 icons through `draw` in shapes mode at 16 and 32 px, `GR_GDIOBJECTS` unchanged (`render::gdi_lock`); existing digit tests pinned to `digits()` stay green.
- **Done**: shapes appear in the app with level 0 and neutral fill (real levels come in T9/T10); check command green.
- **Depends on**: T2.

### S3C-T9 – Real levels and tones for CPU, RAM, GPU, mouse (FR-2 AC11)
- **Files**: `src/app.rs`.
- **What**: `fn look_for(&self, metric: Metric, value: Option<u32>, charging: bool) -> Look` from the config: CPU `rising(cpu_warn, cpu_crit)` + `percent_level`, RAM `rising(ram_warn, ram_crit)` + `percent_level`, GPU `rising(gpu_warn, gpu_crit)` + `gpu_level(gpu_scale_min, gpu_scale_max)`, mouse `falling(mouse_warn, mouse_low, charging)` + `percent_level`; `report`, `gpu_to`, `mouse_to` call `update_look_to` with it.
- **Tests**: with the default config CPU 90 `Ok` / 91 `Warn` / 96 `Crit`, RAM 60 / 61 / 86, GPU 95 °C level 100 `Crit`, 25 °C level 0 `Ok`; mouse 41 `Ok`, 40 `Warn`, 20 `Crit`, 20 charging `Ok` with `charging = true`, asleep and `Lost` → `Look::default()`; `None` (failed read) → level 0, `Tone::None`; a custom config (`cpu_warn = 50`) changes the tone; in digits mode a tone-only change does not redraw (digits keep today's rule); a theme change (`restyle_to` with the other `ShapeColors`) recolours a `Warn` slot.
- **Done**: icons fill and colour by value; check command green. **Status: done.**
- **Depends on**: T8.

### S3C-T10 – Timer ring level (FR-2 AC11, Q-SH3, FR-5 AC6)
- **Files**: `src/sources/timer.rs`, `src/app.rs`.
- **What**: `pub fn ring_level(t: &Timer, now: Instant, ring: Duration) -> u8` (pure): countdown = remaining / total in percent, rounded up (0 only when nothing is left; total 0 → 0); stopwatch = (elapsed mod `ring`) / `ring`, rounded down (grows and wraps). `timer_to` passes `Look { level: ring_level(.., stopwatch_ring_min × 60 s), tone: Tone::Timer, charging: false }`.
- **Tests**: countdown 100 at start, 50 at half, 1 one second before the end, 0 when finished, 100 after reset; zero-length countdown 0; stopwatch 0 stopped, 50 at 30 min with a 60 min ring, back to 0 at 60 min (wrap), 1 just after 61 min; paused value constant; app, shapes mode: stopped timer not redrawn over 120 s (FR-5 AC6), a running 2 min countdown redraws once per distinct `ring_level` value, tone is `Timer`.
- **Done**: the ring shrinks / grows in the app; check command green. **Status: done.**
- **Depends on**: T8 (independent of T9).

### S3C-T11 – Menu item «Фигуры» (FR-2 AC9) – DONE
- **Files**: `src/text.rs`, `src/app.rs`, `src/main.rs`.
- **What**: `text::MENU_SHAPES = "Фигуры"`; `MenuCommand::ToggleShapes` (id 7, added to `FIXED`); `menu_items(visible, minutes, autostart, shapes: bool)` places it after «RAM», before «Автозапуск», checked = shapes; `pub fn set_icon_style(&mut self, s: IconStyle, apply) -> Result<(), Error>` sets `config.icon_style` and calls `restyle_to(Style { icon_style: s, ..self.style }, apply)` (every visible icon redrawn once, nothing if unchanged); `main.rs`: the menu reads `config.icon_style`, the command flips it, applies with `tray::modify` and calls `save_config`.
- **Tests**: `fr_5_ac4_menu_commands_round_trip` and `fr_5_ac4_menu_items_order` include the new item (checked in shapes mode, unchecked in digits); `set_icon_style(Digits)` from shapes calls `apply` once per visible slot and the pixels equal `render::pixels`; setting the same style again: no `apply`; toggle then `save_config` then `config::load` round trip in a temp folder gives `Digits`.
- **Done**: mode switches from the menu without restart and survives a restart; check command green.
- **Depends on**: T8.

### S3C-T12 – SPEC and decisions – DONE
- **Files**: `docs/SPEC.md`, `docs/decisions.md`.
- **What**: FR-2 AC10: pictures may use `c` (accent, RAM contacts) besides `#`/`o`/`.`; the timer ring has no picture and is always drawn by code with anti-aliasing (exception to «16–23 use pictures»); the charging bolt is a pixel picture at 16/20 and a vector over the fill from 24; AC11: outline is a dimmed grey per theme (not the status colour), no value = level 0 with the neutral outline-colour fill (GPU bulb grey), rising rule «strictly above», mouse rule inclusive, timer level per Q-SH3 (`stopwatch_ring_min`); §3 menu adds «Фигуры»; §5 config row lists `icon_style`, `ram_*`, `mouse_warn`, `gpu_scale_*`, `stopwatch_ring_min`, `[colors.dark]`/`[colors.light]`; §9 stage row «3c. Shape icons | FR-2 AC9–AC13»; decisions: one line each for the items above, the `step` redraw key, shape colours as constants in `theme.rs` copied from the approved preview.
- **Tests**: none (docs only); check command green.
- **Depends on**: T9, T10, T11.

## Check by hand (user)
- [ ] 100 %, 125 %, 150 %, 200 %, 300 %: shapes are crisp, no grey fringe at 16 and 20, good-looking at 32 and above
- [ ] Dark and light theme next to the clock; icons told apart without labels
- [ ] Threshold colours: CPU/RAM/GPU green → yellow → red, mouse inverted, charging green with the bolt, timer blue; no value = grey (GPU bulb grey)
- [ ] Timer ring shrinks during a countdown, grows and wraps for the stopwatch, stays still when stopped or paused
- [ ] Switching shapes/digits from the menu works without restart and is kept after a restart
- [ ] No GDI growth after one hour (`GetGuiResources`) in both modes

### Final list for the stage (S3C-T12)
- [ ] 100, 125, 150, 200, 300 % scaling: shapes are crisp, good-looking at 32 and above
- [ ] No grey fringes on the shapes at 16 and 20 px
- [ ] Dark and light theme: icons are told apart without labels
- [ ] Threshold colours: CPU/RAM/GPU green, yellow, red; mouse inverted; charging green; timer blue
- [ ] Mode switch from the menu works without restart and survives a restart
- [ ] No GDI growth after one hour (`GetGuiResources`) in both modes

## Open questions and risks
- FR-11 tones for digits (S14-T2/T3: `Tone`, orange/red digits) are not in the code, although PR #21 is merged; only S14-T1 (thresholds) landed. S3C does not add them (digits keep today's colours). When stage 14 continues, it should reuse `theme::Tone`/`rising` from T2 instead of a second enum. Confirm this is expected.
- No value: the GPU bulb is always filled, so «empty silhouette without a status colour» is done as the outline colour fill (T2 `fill(Tone::None)`). Default taken; say if the bulb should be the track colour instead (needs a `shapes.rs` change).
- Colour constants exist twice (`theme.rs` and the preview in `examples/dump_icons.rs`); the example cannot include `theme.rs` once it imports `config`. Kept as is; a mismatch only affects the preview sheets.
- A 16–23 px timer ring redraws on every percent (anti-aliased); for a 25 min countdown that is about one redraw per 15 s – within NFR-2.
