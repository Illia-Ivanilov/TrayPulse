# Stage 3 – Draw a value into an icon (FR-2, NFR-4)

Source: `docs/SPEC.md` FR-2, §6 (theme row), §7 NFR-4 and performance rules, §8 Testing, §9 Stages (row 3), §10 open question about «100» (also `docs/questions.md`).
Starting point: the tray shows one static icon `tray::OwnedIcon::stock()` (`CopyIcon` of `IDI_APPLICATION`), created once in `main::run` and stored in `app::State`. `wnd_proc` re-adds it on `Event::TaskbarCreated` via `tray::add`. `tray.rs` has `add` / `delete` but no `NIM_MODIFY`. `classify` knows `TaskbarCreated`, `ShowMenu`, `Command`. UI texts live in `src/text.rs`. `windows` 0.62.2 already has `Win32_Graphics_Gdi` and `Win32_System_Threading` (`GetGuiResources`).

Out of this stage (do not add): any data source or 1 s timer (stage 4, the tray shows «–» until then), more icons than the one in `ICON_IDS`, config file (stage 8: drawing constants stay `const` in `render.rs` until then), per-monitor DPI handling beyond the spec (`WM_DPICHANGED` etc.).

Constraint (from the S3-T3 decision): `src/render.rs` is also compiled into `examples/dump_icons.rs` via `#[path = "../src/render.rs"] mod render;`, so it must stay self-contained: only `std` and `windows`, no `crate::tray`, `crate::app`, `crate::error`, `crate::text`. Consequences: `OwnedIcon` moves from `tray.rs` to `render.rs` (tray takes `&render::OwnedIcon`), render functions return `windows::core::Result<T>` (converted to `Error` by the existing `From` at the call site), and the «–» glyph is passed in or kept as a render `const` re-exported from `text.rs`.

## New dependencies / `windows` features

- New dev-dependency `png` (approved by the user), used only by `examples/dump_icons.rs`; it never reaches the release exe, so NFR-1 is unaffected.
- New `windows` features: `Win32_UI_HiDpi` (`GetSystemMetricsForDpi`, `GetDpiForSystem`), `Win32_System_Registry` (`RegGetValueW` for `SystemUsesLightTheme`). Checked in the `windows` crate docs (Context7): `GetGuiResources` is in `Win32::System::Threading` (already enabled).

## Branches (size)

Estimated total is ~670 changed lines, over the 400–500 limit, so the stage ships as two MRs:

| MR | Branch | Tasks | Est. lines |
| --- | --- | --- | --- |
| 1 | `feat/fr-2-render` | S3-T1, S3-T2, S3-T3 | ~420 |
| 2 | `feat/fr-2-tray-redraw` (from `develop` after MR 1 is merged) | S3-T4, S3-T5, S3-T6 | ~250 |

## Tasks

### S3-T1 – Pure formatting: `format_value`, `font_height` (done, efa2359)
- **Files**: `src/render.rs` (new), `src/text.rs` (`NO_VALUE = "–"`, see the constraint above), `src/main.rs` (`mod render;`).
- **What**:
  - `format_value(v: Option<u32>) -> String`: `None` → «–», numbers as plain digits, no units. Default for 100 is «100» (narrow rendering, see S3-T6).
  - `font_height(chars: usize, size: i32) -> i32`: pixel height of the font for a string of `chars` characters in a `size` px icon. Pure, constants are `const` in `render.rs` (not user tunables; config arrives at stage 8). Also a pure `font_width(chars, size) -> i32` (0 = font default) so 3 characters are condensed through `LOGFONTW.lfWidth` instead of needing a separate narrow font face.
  - Until S3-T2 uses them, mark items `#[cfg_attr(not(test), allow(dead_code))]` or call them so clippy `-D warnings` stays green.
- **Tests (unit, in `render.rs`)**:
  - `fr_2_ac1_format_value` – 0, 7, 42, 99, 100 → «0», «7», «42», «99», «100»; `None` → «–».
  - `fr_2_ac2_font_height` – 1, 2, 3 characters at 16 and 32 px: every result is in `1..=size`, more characters never give a larger height, 32 px gives a larger height than 16 px for the same count; exact expected values for the six cases are fixed in the test.
- **Done**: check command green.
- **Covers**: FR-2 AC1, AC2.
- **Depends on**: –

### S3-T2 – GDI text to `HICON`, leak test (done, 22a8c14)
- **Note**: the AND mask is initialised from alpha (per the learn.microsoft.com alpha cursor sample) and glyph ink is centred vertically (`center_rows`); both were added in S3-T3 (b9298bc), see `docs/decisions.md`.
- **Files**: `src/render.rs`, `src/tray.rs` (`OwnedIcon` moves to `render.rs`, see the constraint above; tray imports it).
- **What**:
  - `render::pixels(text, size, color) -> windows::core::Result<Vec<u32>>`: memory DC, 32-bit top-down `CreateDIBSection` of `size`×`size`, black background, white text with a `CreateFontIndirectW` font (`font_height` / `font_width`, `ANTIALIASED_QUALITY`, not ClearType), centred `DrawTextW`. Then the pure `to_argb(gray: &[u32], color) -> Vec<u32>`: alpha = brightness, RGB = `color`. DC, DIB, font and the previously selected objects are released through small RAII guards on every path.
  - `render::icon(text, size, color) -> windows::core::Result<OwnedIcon>`: builds a 32-bit colour bitmap from `pixels` plus a monochrome mask, `CreateIconIndirect`, deletes both bitmaps right after (the icon keeps its own copies).
  - Verify on learn.microsoft.com before writing: `CreateIconIndirect` with a 32 bpp colour bitmap (straight vs premultiplied alpha, whether the mask is still required), `CreateDIBSection`, `SelectObject` restore order, `DrawTextW`.
  - GDI tests share one process, so every test that creates GDI objects takes a shared test lock (`static GDI_LOCK: Mutex<()>` under `#[cfg(test)]`), including the existing `fr_1_2_owned_icon_destroyed_on_drop`.
- **Tests (unit, in `render.rs`)**:
  - `fr_2_ac6_alpha_is_brightness` – black → alpha 0, white → alpha 255 with RGB = colour, mid-grey → mid alpha.
  - `fr_2_ac6_icon_has_requested_size` – `icon("42", 24, white)`, `GetIconInfo` + `GetObjectW` on the colour bitmap gives 24×24 (bitmaps from `GetIconInfo` deleted after).
  - `fr_2_ac3_no_gdi_leak_over_10000_icons` – one warm-up icon, then `GetGuiResources(GetCurrentProcess(), GR_GDIOBJECTS)`, 10 000× create + drop, count again: equal. Runs in CI with plain `cargo test`.
- **Done**: check command green; the leak test takes a few seconds at most (note the time in the commit body if it is over 5 s).
- **Covers**: FR-2 AC3, AC6 (drawing and release part).
- **Depends on**: S3-T1.

### S3-T3 – `cargo run --example dump_icons` (PNG) (done, b9298bc)
- **Files**: `examples/dump_icons.rs` (new), `src/render.rs` (two pure helpers), `Cargo.toml` (dev-dependency `png`), `docs/SPEC.md` (AC4 wording).
- **What**:
  - Pure `on_background(argb: &[u32], bg: u32) -> Vec<u32>`: opaque composite of the icon pixels over a solid colour (straight alpha blend per channel).
  - Pure `scale_nearest(pixels: &[u32], size: usize, factor: usize) -> Vec<u32>`: nearest-neighbour upscale, no smoothing.
  - Both are used only by the example, so in the binary they carry `#[cfg_attr(not(test), allow(dead_code))]` with a one-line comment.
  - `examples/dump_icons.rs`: `#[allow(dead_code)] #[path = "../src/render.rs"] mod render;` (no `src/lib.rs`, crate layout unchanged). For «7», «42», «100», «–» at 16, 24, 32 px renders in white text over black (dark theme) and black text over white (light theme), writes each as PNG plus a ×8 nearest copy to `target/icons/` (directory created if missing), names like `42-24-dark.png`, `42-24-dark-x8.png`, `none-16-light.png`. File writing and `png` encoding live only in the example. Errors print to stderr and exit non-zero.
  - Update FR-2 AC4 in `docs/SPEC.md`: `--dump-icons` / BMP → `cargo run --example dump_icons` / PNG with dark and light background and ×8 copies (same commit).
- **Tests (unit, in `render.rs`, no files written)**:
  - `fr_2_ac4_on_background` – alpha 0 gives the background, alpha 255 gives the text colour, mid alpha gives the blend; result is opaque.
  - `fr_2_ac4_scale_nearest` – a 2×2 input ×8 gives 16×16 where every 8×8 block equals its source pixel.
  - The example itself is compiled and linted by `cargo clippy --all-targets` and `cargo test` (build only).
- **Done**: check command green; `cargo run --example dump_icons` fills `target/icons/` with 48 PNGs (4 values × 3 sizes × 2 themes × {1, ×8}).
- **Covers**: FR-2 AC4.
- **Depends on**: S3-T2.
- **Check by hand**: open the PNGs; digits are centred and not clipped, «100» fits (input for S3-T6).

### S3-T4 – Theme colour from `SystemUsesLightTheme` (done, 722eeae)
- **Files**: `src/theme.rs` (new; render is already past ~300 lines), `src/main.rs` (`mod theme;`), `Cargo.toml` (feature `Win32_System_Registry`).
- **What**:
  - Pure `text_color(light: Option<u32>) -> u32` (RGB): `Some(0)` or `None` → white, any other value → black.
  - Thin `read_light_theme() -> Option<u32>`: `RegGetValueW(HKEY_CURRENT_USER, "Software\Microsoft\Windows\CurrentVersion\Themes\Personalize", "SystemUsesLightTheme", RRF_RT_REG_DWORD, ...)`; any error → `None` (undocumented value, white text). Verify the signature (Context7 shows `RegGetValueW(hkey, subkey, value, flags, pdwtype, pvdata, pcbdata) -> WIN32_ERROR`).
- **Tests (unit)**:
  - `fr_2_ac7_text_color_from_theme` – `Some(0)` white, `Some(1)` black, `None` white.
  - `fr_2_ac7_read_light_theme_does_not_panic` – call it; result is `None`, `Some(0)` or `Some(1)` (machine-independent assertion).
- **Done**: check command green.
- **Covers**: FR-2 AC7 (colour logic and read).
- **Depends on**: S3-T1 (MR 2 starts here).

### S3-T5 – Drawn icon in the tray, redraw on DPI / settings / Explorer restart (done, 2320e9d)
- **Files**: `src/tray.rs` (`modify(hwnd, id, icon)` with `NIM_MODIFY` + `NIF_ICON`), `src/app.rs`, `src/main.rs`, `Cargo.toml` (feature `Win32_UI_HiDpi`).
- **What**:
  - `Style { size: i32, color: u32 }`; `current_style()` = `GetSystemMetricsForDpi(SM_CXSMICON, GetDpiForSystem())` + `text_color(read_light_theme())`.
  - `State` keeps `icon`, `style` and the shown text (`format_value(None)` at this stage). `run` renders the icon instead of `OwnedIcon::stock()`; `stock()` is removed or kept only for tests (no dead code).
  - `classify` learns `WM_DISPLAYCHANGE` and `WM_SETTINGCHANGE` → `Event::StyleChanged`. The window procedure recomputes the style and redraws only if it differs from the stored one (performance rule; this also covers `ImmersiveColorSet` without parsing `lparam`). See Q1.
  - `TaskbarCreated`: recompute style, redraw, `tray::add` with the new icon.
  - Pure-ish helper in `app.rs`: `replace_icon(slot: &mut OwnedIcon, new: OwnedIcon, apply: impl FnOnce(&OwnedIcon) -> Result<(), Error>)` calls `apply` (here `tray::modify`) with the new icon and drops the old one only afterwards; an `apply` error is logged, the new icon is kept (`TaskbarCreated` re-adds it).
  - Note in `docs/decisions.md`: icon size uses system DPI per spec; a scale change may need sign-out (see Risks).
- **Tests (unit, in `app.rs`)**:
  - `fr_2_ac5_display_and_setting_change_map_to_style_changed` – `WM_DISPLAYCHANGE`, `WM_SETTINGCHANGE` → `Some(Event::StyleChanged)`; existing classify tests stay green.
  - `fr_2_ac6_old_icon_destroyed_after_modify` – inside `apply` the old handle is still valid (`GetIconInfo` ok); after `replace_icon` returns it is not (takes `GDI_LOCK`).
- **Done**: check command green; `cargo run` shows «–» in the tray.
- **Covers**: FR-2 AC5, AC6 (order of `NIM_MODIFY` and destroy), AC7 (re-read on setting change).
- **Depends on**: S3-T2, S3-T4.
- **Check by hand**: «–» is shown instead of the stock icon; switching Settings → Personalization → Colors → "Choose your Windows mode" between light and dark recolours it without restart; changing scale (100/150/200%) and restarting Explorer gives a sharp icon of the right size; after `taskkill /f /im explorer.exe` + `start explorer.exe` the drawn icon returns.

### S3-T6 – Resolve «100», manual readability check (AC8, NFR-4) (decision deferred, manual checks pending)
- **Files**: `docs/decisions.md`, `docs/questions.md` (mark the «100» question resolved), and only if «100» is unreadable: `src/render.rs` (`format_value` clamps to «99») plus the updated `fr_2_ac1_format_value` expectation (spec AC1 still lists 100 as a tested input).
- **What**: the user judges the `dump_icons` output and the live tray; the decision (narrow «100» or «99») is written to `docs/decisions.md`.
- **Tests**: none new unless the clamp is chosen (then the AC1 test changes in the same commit).
- **Done**: decision recorded, user confirmed the manual list below.
- **Covers**: FR-2 AC8, NFR-4.
- **Depends on**: S3-T3, S3-T5.

## Check by hand (AC8, NFR-4; the stage is not closed without the user's confirmation)

- [ ] «7», «42», «100», «–» readable at 16 px (100%), 24 px (150%), 32 px (200%) in the dumped PNGs, dark and light variants (×8 copies for detail).
- [ ] Live tray at 100%, 150%, 200% scale, light and dark taskbar: «–» is sharp and readable (only «–» is live until stage 4; digits are judged from the dumps, see Q3).
- [ ] Theme switch recolours the icon without restart.
- [ ] Icon returns after an Explorer restart.
- [ ] «100» decision written to `docs/decisions.md`.
- [ ] Private Bytes still < 5 MB, GDI objects column in Task Manager stays flat over a few minutes of theme switching.

## Acceptance coverage

| AC | Automated | Manual |
| --- | --- | --- |
| FR-2 AC1 | S3-T1 | – |
| FR-2 AC2 | S3-T1 | – |
| FR-2 AC3 | S3-T2 | – |
| FR-2 AC4 (example + PNG, wording updated in SPEC) | S3-T3 (composite, ×8 scale; example builds in CI) | S3-T3 |
| FR-2 AC5 | S3-T5 (classify) | S3-T5 |
| FR-2 AC6 | S3-T2 (alpha, size, release), S3-T5 (order) | – |
| FR-2 AC7 | S3-T4 (colour), S3-T5 (re-read) | S3-T5 |
| FR-2 AC8, NFR-4 | – | S3-T6 |

## Open questions and risks

Q1 (default applies unless you object)
Problem: AC7 says re-read the theme on `WM_SETTINGCHANGE` with `ImmersiveColorSet`; checking that string means reading a pointer from `lparam`.
Options: (a) on every `WM_SETTINGCHANGE` re-read size and colour (one registry read) and redraw only if they changed – no pointer parsing, also catches other setting changes; (b) compare the `lparam` string to `ImmersiveColorSet` first – exact to the letter of AC7, adds an unsafe string read.
Recommendation: (a); record in `docs/decisions.md`.
What is blocked: S3-T5.

Q2 (resolved by the user)
Dump format: `cargo run --example dump_icons` writes PNGs via the `png` dev-dependency to `target/icons/`, over black (dark) and white (light) backgrounds, plus ×8 nearest-neighbour copies; render code shared via `#[path]`, no `src/lib.rs`. Planned in S3-T3; SPEC AC4 is updated there.

Q3
Problem: until stage 4 the live tray only shows «–», so «7», «42», «100» cannot be seen in the real tray at this stage.
Options: (a) judge digits from the dumps now, recheck the live tray at stage 4 manual checks; (b) add a debug-only `--show <text>` flag – extra code not in the spec.
Recommendation: (a).
What is blocked: S3-T6 completeness of AC8.

Risks:
- `GetDpiForSystem` returns the system DPI fixed at sign-in; under PerMonitorV2 a scale change without sign-out may not change the icon size. The spec mandates this API; manual checks note the behaviour.
- The GDI leak test counts process-wide objects; parallel tests that create GDI objects can make it flaky, hence the shared `GDI_LOCK` and a warm-up icon. If it is still flaky on CI, move it to a separate test binary (needs a lib target, ask first).
- `render.rs` compiled twice (binary and example) means unused items warn in one of them; the example uses `#[allow(dead_code)]` on the module, the binary marks example-only helpers. Any `crate::` import added to `render.rs` breaks the example build (caught by CI).
- `CreateIconIndirect` alpha handling (straight vs premultiplied, mask) must be checked on learn.microsoft.com; wrong handling shows dark fringes, visible only by hand.
- `SystemUsesLightTheme` is undocumented; missing value gives white text.
- Condensing «100» through `lfWidth` may still be unreadable at 16 px; the fallback is «99» (S3-T6).
