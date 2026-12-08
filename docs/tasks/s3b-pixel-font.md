# Stage 3b – Pixel font for tray digits (FR-2, NFR-4 rework)

Branch: `feat/pixel-font`. Source: the user's task text (pixel font instead of GDI font). Replaces the GDI text path of FR-2 AC2/AC4/AC6 (see Q-PF2 in `docs/questions.md`).

Starting point: `src/render.rs` draws text with `CreateFontW` + `DrawTextW`, alpha = brightness, `center_rows`; `pixels(text, size, color)` and `icon(...)` are used by `app.rs`, `examples/dump_icons.rs`, `examples/make_ico.rs`. `render.rs` is compiled into the examples via `#[path]`, so `font.rs` must be self-contained (std only) and be included the same way.

Out of scope: new characters (`%`, `°`, letters), a GDI fallback, new crates, sizes below 16.

## Tasks

### S3B-T1 (done) – `src/font.rs`: glyph data, parsing, layout (~300 lines, mostly glyph pictures)
- Glyph pictures as `&str` rows for 16 (two stroke variants: `16a` 1 px, `16b` 2 px), 20, 24, 28, 32: `0`–`9`, narrow `1`, `–`. Metrics from the user's table as a starting point.
- Parse once per size with `OnceLock` into bit masks. `layout(text, size) -> Glyphs { width, height, pixels }` (pure, no WinAPI): picks the set (exact size, else integer multiple, else largest set ≤ size, centred; Q-PF3), narrow `1` only as the first char of a 3-char string, gap per size, centring with the odd remainder down and right. Unknown char: `debug_assert!` + `–`.
- Tests: every glyph has height rows, width columns, only `#` and `.`; glyphs of one size pairwise different; `0`…`199` and `–` fit the canvas at every size; fixed top-left coordinates for `"5"` and `"42"` at 16; 40 = 20 × 2 with no half pixels.

### S3B-T2 (done) – Font sheet in `examples/dump_icons.rs` (~80 lines) and STOP
- `target/icons/font-sheet*.png`: all symbols of all sizes, plus `0 5 42 88 100 199 –`, on black and white, ×8 nearest neighbour; at 16 both stroke variants side by side.
- I look at it, fix obvious problems (3/8, lost 1, 5/6), then stop and show the user. Nothing is wired until the user picks the 16 px variant and approves the glyphs.

### S3B-T3 (done) – Wire `font.rs` into `render.rs`, delete the GDI font (~-150/+60 lines)
- `pixels()` fills the DIB from `layout`: lit pixel = text colour, alpha 255; unlit = alpha 0. Remove `CreateFontW`, `DrawTextW`, `font_height`, `font_width`, `center_rows`, the brightness path of `to_argb` and their tests. Colours, theme, charging green, `OwnedIcon`, `and_mask`, `gdi_lock` stay.
- Update `examples/make_ico.rs` per Q-PF1. Update SPEC FR-2 AC2/AC4/AC6 per Q-PF2. Chosen 16 px variant and the metrics go to `docs/decisions.md`; the unused variant is deleted.
- Tests: existing GDI leak test (AC3) passes; `app.rs` tests that call `render::pixels` still pass; a pixel-level test that alpha is only 0 or 255.

## Check by hand (user)
- [ ] 100%, 150%, 200%: digits crisp, no grey edges (Magnifier)
- [ ] Dark and light theme: readable next to the clock, not noticeably thinner or bolder
- [ ] «100» in CPU/RAM and mouse, «1xx» in GPU: complete, not clipped
- [ ] Value change 9 → 10 → 100: digits do not jump vertically

## Size
About 400–450 changed lines excluding glyph pictures; one MR is fine if the glyph data stays under ~250 lines, otherwise split at S3B-T2.
