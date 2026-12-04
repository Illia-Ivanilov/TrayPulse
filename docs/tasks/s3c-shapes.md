# Stage 3c – Shape icons (FR-2 extension)

Branch: `feat/shape-icons` (from `develop`, S3B merged). Source: the request of 2026-12-04, `docs/questions.md` Q-SH1…Q-SH6. Answers (2026-12-04): all accepted, see the end of Q-SH in `docs/questions.md`. Order: T3–T7 first (no config), then T7 stop, then merge of FR-11 into `develop`, then T1, T2, T8, T9. Mouse thresholds for shapes are inclusive (≤ `mouse_warn` yellow, ≤ `mouse_low` red). Digits mode (`font.rs`, `render::pixels`) is not touched.

Out of scope: letters or digits on silhouettes, animation, hysteresis, a settings window, new crates.

Size: about 1200 changed lines; two MRs if needed: (1) T3–T7 with the preview (no behaviour change in the app), (2) T1, T2, T8, T9.

## Tasks

### S3C-T1 – Config: `icon_style` and shape tunables (after Q-SH1, Q-SH2)
- **Files**: `src/config.rs`.
- **What**: `enum IconStyle { Shapes, Digits }` (serde lower-case, default `Shapes`); a value that is not one of the two names falls back to the default and logs one WARN line (custom deserialiser, a wrong-typed value stays a corrupt file); `ram_warn`/`ram_crit`, `mouse_warn`, `gpu_scale_min`/`gpu_scale_max`, `stopwatch_ring_min`, `[colors.dark]`/`[colors.light]` with `ok`/`warn`/`crit`/`timer`; defaults, ranges, clamping.
- **Tests**: defaults; `icon_style` parsing; unknown value gives the default and a log line; partial file; round trip; clamping (`gpu_scale_min < gpu_scale_max`, `crit ≥ warn`); a bad colour string gives the default.

### S3C-T2 – Levels and tones, pure (after T1)
- **Files**: `src/shapes.rs` (or `theme.rs` next to FR-11 `Tone`, decided with Q-SH2).
- **What**: `level(metric, value, config) -> u8` and `tone(...)` for rising (CPU, RAM, GPU) and falling (mouse) metrics; charging wins; `None` is level 0 without a tone.
- **Tests**: every threshold at −1 / 0 / +1; GPU scale ends; stopwatch wrap; charging beats low; contrast ≥ 3 : 1 of each colour pair against `#202020` / `#F3F3F3`.

### S3C-T3 – `shapes.rs`: pictures at 16 px and filling by rows
- **Files**: `src/shapes.rs` (std only), `src/main.rs` (`mod shapes`).
- **What**: `Kind { Cpu, Ram, Gpu, Mouse, Timer }`, `Style` (fill, track, outline colours), `shape(kind, level, size, style) -> Vec<u32>` (ARGB, straight alpha, alpha 0 or 255 for pictures); picture tables `#` outline / `o` inner / `.` empty for CPU (10×10 chip, 4 pins per side at 4, 6, 9, 11, 8 inner rows), RAM (14×8, contacts at 2, 4, 6, 9, 11, 13, 6 inner rows), GPU thermometer (base 4 bulb rows), mouse (8×14, 11 inner rows), timer ring (radius 6, thickness 2, clockwise arc from 12 o'clock); `filled = round(base + level × (N − base))`; sizes 17–19 centre the 16 picture (Q-SH4).
- **Tests**: every picture has the right height and row width and only `#`, `o`, `.`; inner rows of every glyph are not empty; `filled` is monotone in `level` and hits `base` and `N`; outline is exactly 1 px; alpha is 0 or 255.

### S3C-T4 – 20 px pictures
- **Files**: `src/shapes.rs`.
- **What**: the same five pictures, a little more detailed; sizes 21–23 centre them.
- **Tests**: the T3 test set runs over both sizes.

### S3C-T5 – Vector primitives, CPU and RAM
- **Files**: `src/shapes.rs`.
- **What**: signed distance for rounded rectangle, circle, ring arc; `coverage = clamp(0.5 − d, 0, 1)`; «over» compositing in straight alpha; layers track → fill by level → outline (≈ 6 % of the size, fill inset from the outline); one `Vec<u32>` per icon, no allocation in the pixel loop. CPU: rounded body, inner die with a cut corner, 4–5 pins per side, fill rises inside the die. RAM: board with four chips, key notch at the bottom, gold contacts, fill in the chips. Exact size, never scaled.
- **Tests**: buffer `size × size`; level 0 differs from level 100; alpha within 0–255 (by construction); corner pixel transparent; deterministic; sizes 24, 28, 32, 36, 40, 48, 64 and an odd one (e.g. 30).

### S3C-T6 – Vector GPU, mouse, timer
- **Files**: `src/shapes.rs`.
- **What**: thermometer (stem and bulb, 2–3 scale ticks at larger sizes), ergonomic mouse body with button split, scroll-wheel slot at larger sizes, charging bolt over the fill; timer ring (shrinking or growing) with a dot at the arc end at larger sizes. No digits or letters.
- **Tests**: same set as T5 for the three kinds; the bolt changes pixels only when charging; timer arc grows monotonically with level.

### S3C-T7 – Preview sheets, then STOP
- **Files**: `examples/dump_icons.rs`.
- **What**: `target/icons/shapes-sheet-<size>-{dark,light}.png` for 16, 20, 24, 28, 32, 40, 48, 64: five icons at levels 0, 25, 50, 75, 100 in threshold colours on black and white, plus an x8 nearest copy; 24 px also as picture variant (Q-SH5).
- **Stop**: show the sheets to the user; nothing is wired into the app before the look is confirmed.

### S3C-T8 – Wire into the app (after the look is confirmed)
- **Files**: `src/app.rs`, `src/render.rs`, `src/text.rs`, `src/main.rs`.
- **What**: `icon_style` selects the drawing; the menu item «Фигуры» (text in `text.rs`) toggles it, saves the config and redraws all icons at once; size from `GetDpiForSystem` as today; restyle on DPI/theme change as today; redraw only when the picture or tone changes.
- **Tests**: AC3 leak test (10 000 icons) for both modes; the menu command round trip; toggling redraws every visible slot once; no redraw when the picture is unchanged.

### S3C-T9 – SPEC and decisions
- **Files**: `docs/SPEC.md`, `docs/decisions.md`.
- **What**: FR-2 AC9–AC12 (shapes, sizes, `icon_style`, sheets), §5 config keys, §3 menu, the S3C manual checks; decisions lines.

## Check by hand (user)
- [ ] 100 %, 125 %, 150 %, 200 %, 300 %: shapes are crisp, no grey fringe at 16 and 20, good-looking at 32 and above
- [ ] Dark and light theme next to the clock; icons told apart without labels
- [ ] Threshold colours: CPU/RAM/GPU green → yellow → red, mouse inverted, timer blue
- [ ] Switching shapes/digits from the menu works without restart
- [ ] No GDI growth after one hour (`GetGuiResources`) in both modes
