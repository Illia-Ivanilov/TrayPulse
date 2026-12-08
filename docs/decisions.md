# Decisions

One line each: date – decision – reason.

2026-11-24 – UI language is Russian only, texts in a resource file – the plan is Russian, multiple languages are after MVP.
2026-11-24 – SUPERSEDED (D3DKMT, 2026-11-26) GPU vendor for MVP is NVIDIA (`nvml-wrapper`); AMD is after MVP – the author's GPU is NVIDIA.
2026-11-24 – `docs/SPEC.md` is in English, UI strings quoted in Russian – project rule: docs in English; the original Russian plan stays in git history.
2026-11-24 – Stages are numbered 1–9 as in the plan; stage 1 is manual, `/run-stage` starts at 2 – keeps task IDs `S2-T1` aligned with the plan.
2026-11-24 – Crate, exe, `%APPDATA%`/`%LOCALAPPDATA%` folders, mutex and registry value are named `traypulse` (was `taskmon`) – matches the repository; renamed before any code depended on it.
2026-11-24 – Russian UI texts are `const` strings in `src/text.rs` (Q1 option a) – no rc compiler step, compile-time checked.
2026-11-24 – A failed `tray::add` at start is logged, not fatal – `TaskbarCreated` re-adds the icons; a start without an icon is better than no process.
2026-11-24 – `NO_VALUE` («–») stays in `src/render.rs`, not `text.rs` – `render.rs` is compiled alone into `examples/dump_icons.rs` via `#[path]` and cannot import `crate::text`; a re-export in `text.rs` would be an unused import until stage 4.
2026-11-24 – `render::center_rows` centres the lit rows vertically after drawing (added in S3-T3 together with the AND-mask fix) – `DrawTextW` centres the line box, so digits and «–» sat off-centre.
2026-11-24 – Every `WM_SETTINGCHANGE` / `WM_DISPLAYCHANGE` re-reads icon size and colour and redraws only if they changed (Q1 option a) – no unsafe `lparam` string compare for `ImmersiveColorSet`, one cheap registry read.
2026-11-24 – Icon size uses `GetDpiForSystem` per spec (fixed at sign-in); a scale change may need sign-out to take effect.
2026-11-24 – `OwnedIcon::stock()` removed – the runtime icon is always drawn.
2026-11-24 – «100» rendering: keep the current condensed «100» for now, final choice (condensed «100» or clamp to «99») deferred to stage 4 – at 24/32 px it reads well, at 16 px glyphs are 5 px wide, zeros have a grey middle and the «1» hugs the left edge; judge with live values at 100% scale (16 px).
2026-11-24 – Window procedure takes `State` out of the `thread_local` (`with_state`) instead of holding a `RefCell` borrow across `Shell_NotifyIconW`: a re-entrant message during the Shell call finds no state and is ignored, no borrow panic.
2026-11-25 – RAM tooltip uses GB = 2^30 bytes (matches Task Manager) with a decimal comma, e.g. «6,3 из 15,9 ГБ».
2026-11-25 – Tooltip labels are «CPU» and «RAM», the same words as the menu items (Q3).
2026-11-25 – `NIF_SHOWTIP` is set in `NIM_MODIFY` as well as `NIM_ADD`: learn.microsoft.com NOTIFYICONDATAW does not say the flag carries over from `NIM_ADD`, so the standard tooltip is requested on every call.
2026-11-25 – The last visible icon cannot be hidden from the menu (Q1 option a) – otherwise no icon, no menu, no way to exit; revisit at stage 5.
2026-11-25 – Poll interval is `const POLL_INTERVAL_MS = 1000` in `app.rs` until config at stage 8 (Q4 option a) – FR-8 scope, same as the stage 3 drawing constants. Done by FR-8 (S8-T3): now `config.poll_interval_ms`.
2026-11-25 – «100» stays condensed on the icon, `format_value` is not clamped to «99» – the user judged live values in the tray at 100% scale and accepted it; closes the stage 3 deferral.
2026-11-25 – Single digits are drawn larger than two-digit values (`HEIGHT_EIGHTHS_1` vs `HEIGHT_EIGHTHS_N`) – by design, two glyphs need the width; the user saw the difference in the live tray and accepted it.
2026-11-25 – The old `%LOCALAPPDATA%\taskmon` folder and the `Local\taskmon-single-instance` mutex are abandoned by the rename – nothing migrates; delete the old log folder by hand.
2026-11-25 – The timer icon is always visible with no menu checkbox, so CPU and RAM can both be hidden (the «last visible icon» rule from stage 4 is unchanged); the menu stays reachable through the timer icon (stage 5, Q2). SUPERSEDED by S16 (2026-12-06).
2026-11-25 – Timer defaults (stage 5, Q1): (a) starts as a stopped stopwatch showing «0»; (b) stopwatch icon shows seconds in the first minute, then whole minutes, capped at 999; (c) tooltip «Секундомер: 1:05» / «Таймер: 24:59» with « (пауза)» suffix when paused; (d) a click on a finished countdown restarts it from the full duration.
2026-11-25 – Timer menu lengths are `const TIMER_MINUTES = [5, 10, 15, 25, 45, 60]` in `app.rs` until config at stage 8 (FR-5 Q3 option a) – FR-8 scope, same as `POLL_INTERVAL_MS`. Done by FR-8 (S8-T3): now `config.timer_minutes`.
2026-11-25 – Choosing a timer menu item («Секундомер», «Таймер N мин») starts it at once; «Сброс» stops it and shows the start value (stage 5, Q1 e). SUPERSEDED by S16 (2026-12-06).
2026-11-25 – Timer texts (stage 5, Q3): menu «Секундомер», «Таймер N мин», «Сброс»; balloon title «Таймер», body «Таймер на N мин завершён». SUPERSEDED by S16 (2026-12-06).
2026-11-25 – The countdown end is noticed by a one-shot `SetTimer` (id 2) set for the exact remaining time, not only by the 1 s poll; stale fires are harmless (stage 5, Q4 b).
2026-11-26 – SUPERSEDED (D3DKMT, 2026-11-26) GPU (stage 6, Q1): NVML through the `nvml-wrapper` crate, as in the spec.
2026-11-26 – SUPERSEDED (D3DKMT, 2026-11-26) GPU (stage 6, Q3): `nvml.dll` is loaded only by full path (System32 via `GetSystemDirectoryW`, then `%ProgramFiles%\NVIDIA Corporation\NVSMI`) with `Nvml::builder().lib_path`, never the bare name; `main` calls `SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32)`.
2026-11-26 – GPU (stage 6, Q2): no «GPU» menu checkbox; the icon is visible whenever the GPU source works. SUPERSEDED by S16 (2026-12-06).
2026-11-26 – GPU (stage 6, Q4): tooltip «GPU: N °C» / «GPU: –».
2026-11-26 – GPU read every 2 s (`GPU_INTERVAL`), first re-init right after the first failed read, then at most once per 60 s (`GPU_RETRY`), reads continue in between; any read error shows «–» and is logged only when a failure streak starts; both are `const` in `src/sources/gpu.rs` until config at stage 8 – FR-6 AC2/AC3, Q5.
2026-11-26 – GPU (stage 6) replaces NVML with D3DKMT adapter perf data (`D3DKMTEnumAdapters2` + `D3DKMTQueryAdapterInfo(KMTQAITYPE_ADAPTERPERFDATA)`, `windows` feature `Wdk_Graphics_Direct3D`): `nvml.dll` cost ~19 MB Private Bytes (21 MB vs limit 10 MB). `nvml-wrapper`, `Error::Nvml` and `SetDefaultDllDirectories` are removed; user approved.
2026-11-26 – D3DKMT: init enumerates once, keeps the first adapter with temperature > 0 (may be the iGPU on a dual-GPU laptop; selection at stage 10) and closes the rest; `Temperature` is tenths of °C, rounded to nearest whole °C; read error or 0 closes the adapter; no adapter at start means no retries (re-init pacing only for a source that worked before). `Error::Gpu(&'static str)` covers non-status failures.
2026-11-26 – GPU (stage 6): Windows Sandbox check of FR-6 AC1/AC5 skipped by the user; to be done with the FR-9 AC4 Sandbox run. One-hour measurement of the D3DKMT build: Private Bytes 2.2 MB, CPU 0, GDI 23, handles stable at 189.
2026-11-26 – Stage 7 changes from Bluetooth LE to the battery of the Hellyberry HM47 Pro mouse through its 2.4 GHz dongle: the user's main connection is the dongle (the keyboard is wired). Bluetooth LE moves after MVP to stage 10 (FR-10, the former FR-7 kept unchanged in the spec).
2026-11-26 – The dongle is read through the Win32 HID API of the `windows` crate, no `hidapi`; only GET feature 0x05 and reading input report 4, nothing is written to the device (no `HidD_SetFeature`, `HidD_SetOutputReport`, `WriteFile`).
2026-11-26 – Mouse (stage 7): `MOUSE_INTERVAL = 60 s` (GET 0x05 poll and dongle re-search) is a `const` in `src/sources/mouse.rs` until config at stage 8.
2026-11-26 – Mouse (stage 7, Q4): no dongle at start posts `Absent` once (icon hidden, one INFO line); the thread keeps searching every `MOUSE_INTERVAL` because the dongle is removable. Read errors post `Lost` and log once per failure streak (a streak ends with the next parsed report).
2026-11-26 – Mouse (stage 7, Q5): pacing by the `WaitForMultipleObjects` timeout; GET 0x05 goes out on wait timeout, 60 s after the last report 4, not on a wall-clock grid.
2026-11-26 – Icon colours (Q1, S7-T5) are 0xRRGGBB for the ARGB DIB, not `COLORREF`; the earlier `COLORREF` wording is superseded (a `COLORREF` would swap R and B).
2026-11-26 – Mouse (stage 7): `Lost` while the icon is still hidden shows it as «–» (tooltip «Мышь: –»), because the dongle was opened, so it exists; only `Absent` keeps the icon hidden. After `Absent` a failure right after a successful reopen stays quiet (no `Lost`, no log) by design.
2026-11-26 – Config (stage 8, Q0): `serde`, `toml`, `windows-registry` approved; stop and ask if Private Bytes rise by 0.5 MB or more.
2026-11-26 – Config (stage 8, Q1): menu checkboxes only for CPU and RAM; GPU, mouse, timer have none (SPEC §3 updated); S8-T6 dropped. SUPERSEDED by S16 (2026-12-06).
2026-11-26 – Config (stage 8, Q2): `gpu_interval_s` (2, 1-60) and `mouse_interval_s` (60, 10-600) live in config.toml; out of range is clamped with one WARN line; colours and `GPU_RETRY` stay in code.
2026-11-26 – Autostart (stage 8, Q4/Q5): enabled = HKCU Run value, unquoted, equals the current exe path case-insensitively; menu text «Автозапуск».
2026-11-26 – Config (stage 8): clamp bounds are consts in `config.rs`: poll 500-10000 ms, gpu 1-60 s, mouse 10-600 s, timers 1-999 min, at most 10, empty list -> defaults; wrong-typed value = corrupt file; unknown keys ignored.
2026-11-26 – Config (stage 8): clamping logs one generic WARN line (not per key); if the corrupt file cannot be renamed to `.bad` it stays in place and the next save overwrites it.
2026-11-26 – S8-T3 measurement (release, 15 s after start, no config file): exe 315 392 B on develop -> 513 536 B with config/serde/toml wired (+198 KB); Private Bytes 1.98-2.02 MB -> 1.94-2.00 MB (no change) – NFR-1 ok, one-minute and one-hour numbers follow in S8-T8.
2026-11-26 – Config (stage 8): the effective GPU read interval is never shorter than `poll_interval_ms`, because `Gpu::poll` is called only from the poll tick; `gpu_interval_s` below the poll interval reads on every tick. The mouse thread has its own wait and is not tied to it.
2026-11-26 – S8-T5 re-measurement (release, 60 s after start, no config file, scratch APPDATA): Private Bytes 1.82 MB on develop (`serde`/`toml` already in Cargo.toml but unused; exe 315 392 B) and 1.82 MB on feat/fr-8-settings (exe 534 016 B) – no change, NFR-1 ok; one-hour number follows in S8-T8.
2026-11-26 – Autostart (stage 8): lives in its own module `src/autostart.rs` because `config.rs` passed ~400 lines.
2026-11-26 – Autostart (stage 8, Q4): the exe path comparison uses `to_lowercase()` on both sides (Unicode, so a Cyrillic path matches), not `eq_ignore_ascii_case`; a non-UTF-8 exe path is an error, not a lossy value.
2026-11-26 – S9-T1: placeholder `assets/app.ico` (white "TP" on blue, PNG entries 16/20/24/32/48/256) is generated once by `examples/make_ico.rs` and committed; the build never regenerates it, the user replaces it with a logo.
2026-11-26 – S9-T2: exe icon, version resource (`FileDescription` = `TrayPulse`) and manifest go through the single build-dependency `winresource` (`default-features = false`); `embed-manifest` removed. The manifest is inline in `build.rs` with the same content embed-manifest generated (checked with `mt.exe -validate_manifest` on the release exe).
2026-11-26 – S9-T3: release notes use `gh release create --generate-notes` (no hand-written notes file); `contents: write` only in release.yml, ci.yml pinned to `contents: read`.
2026-11-26 – S9-T2: PerMonitorV2 verified at runtime (`GetProcessDpiAwareness` returned 2 on the release exe).
2026-11-26 – S9-T2: winresource writes a leading space before the XML declaration in the manifest; Windows accepts it (known, left as is).
2026-12-03 – Stage 3b: tray digits use a pixel font (`src/font.rs`, no anti-aliasing) instead of the GDI font; sets for 16, 20, 24, 28, 32 px, other sizes scale a set by a whole number (largest `set × k`, ties k = 1). No new crates.
2026-12-03 – Stage 3b: the 16 px set is the 2 px stroke variant, 5×12 digits (17 % of the height), chosen by the user after a live comparison with the 1 px variant and a system font; narrow «1» is 3 px wide, «100» and «199» are 15 px wide. The 1 px variant is deleted.
2026-12-03 – Stage 3b: one- and two-character strings in the 16 px set use a 2 px gap between digits («42» is 12 px wide), three-character strings 1 px; other sets use one gap.
2026-12-03 – Stage 3b: strokes are 10–20 % of the digit height; 16 px (1 px variant dropped) and 28 px (11 %) were accepted by the user as they are.
2026-12-03 – Stage 3b: `examples/make_ico.rs` is deleted (it drew letters); `assets/app.ico` stays until there is a logo. The temporary `--font-compare` flag is removed. The «100» decision of stage 4 stays («100» is shown whole), now through the narrow «1» instead of condensing.
2026-12-03 – Q3 closed: only Windows 11 is verified for 0.1; Windows 10 stays unverified (recorded in README limits). Q4 closed: variant (a), one week of use on the release exe passed, `v0.1.0` tagged on `main`. All 'MVP is done when' items ticked.
2026-12-04 – Shapes (S3C): 24 px uses the vector drawing (chosen by the user after comparing sheets); the 20 px picture centred with a 2 px margin stays only as a preview variant in dump_icons and is not used by the app (it keeps using the 20 px picture for 21–23 px).
2026-12-04 – Shapes (S3C): the outline is a dimmed grey at 60–70 % of the theme brightness – it frames the silhouette without competing with the status fill.
2026-12-04 – Shapes (S3C): the timer ring is always drawn by code and anti-aliased at every size (exception to the 16–23 px pictures) – a 2 px ring on a text picture looks jagged.
2026-12-04 – Shapes (S3C): FR-11 (stage 14) reuses `theme::Tone`, `rising` and `falling` for digit colours instead of a second enum.
2026-12-04 – Shapes (S3C): shape colours are constants in `theme.rs` copied from the approved preview; `examples/dump_icons.rs` keeps its own copy because it cannot import `theme.rs`, a mismatch only affects the preview sheets.
2026-12-04 – Shapes (S3C): the redraw key is `shapes::step` (filled rows at 16–23 px, percent otherwise), plus tone and charging – a level change that does not move a pixel does not redraw.
2026-12-04 – Grids (S3D): the pixel grids in `assets/icons/TrayPulse grids PRO.txt` replace the vector drawing and the 16/20 px pictures from PR #22; the art lives in the .txt and is the source of truth – one hand-drawn art file is easier to review and tune than code shapes.
2026-12-04 – Grids (S3D): `fit(T)` ties go to the larger grid (32 -> 32x1, 48 -> 24x2, 64 -> 32x2) and an odd margin puts the extra pixel right/bottom, as the S3C pictures did.
2026-12-04 – Grids (S3D): fill uses whole-number arithmetic on level and row count with the script thresholds (< 1/6, < 1/2, < 5/6), no float edge cases in the app.
2026-12-04 – Grids (S3D): colour mixing rounds half to even like Python's `round`, so derived colours equal the script's.
2026-12-04 – Grids (S3D): the 3:1 contrast test is removed with `ShapeColors`; contrast is judged by hand in the tray (light yellow on the light panel is on the manual list).
2026-12-04 – Grids (S3D): `tools/render_grids.py` is reference only, not built and not run in CI; a deviation from it is a bug unless listed here.
2026-12-04 – Grids (S3D): the timer is Flat at all sizes (user decision after the preview sheets); the five other shapes are Shaded.
2026-12-04 – Grids (S3D): the 25/50/75 % status rule of the PRO header is used only by the `dump_icons` preview; the app uses the config thresholds, a charging mouse is always green with the real fill level.
2026-12-04 – Grids (S3D): outline alpha bytes are 255/168/84/140/128 for `#` `+` `:` `=` `-` and fill coverage is 85/170/255 with straight alpha, instead of the script's blending over the panel – the sprite stays panel-independent and works on both themes.
2026-12-04 – Grids (S3D): Q-G2 override rule – an override of ok/warn/crit sets only fill n, the other eight colours are derived from it; no new config keys.
2026-12-04 – Grids (S3D): the redraw key is `full * 3 + frac` for row icons and `level` for the timer – equal key means equal pixels.
2026-12-04 – Grids (S3D): grids are parsed once in `State::new` and a parse error fails start-up – the file is embedded and covered by a test, so an error cannot reach a user.
2026-12-04 – Grids (S3D): `dump_icons` includes `theme`/`grids` via `#[path]` and no longer keeps its own palette copy (supersedes the S3C line that says it keeps its own copy).
2026-12-06 – Grids (S3D): the manual checks of stage 3d passed (user), including Private Bytes ≤ 10 MB and idle CPU < 0.5 % on a release build over one hour; stage 3d is closed.
2026-12-06 – Status colours (S14): digits take the shape tone and the grid status fills (yellow/red, overrides included) instead of separate orange/red constants; RAM and the mouse warn are coloured too, mouse thresholds are inclusive as for shapes – one status per value in both modes (user decision).
2026-12-06 – Status colours (S14): digits redraw when the digit colour changes, not on every tone change – `None` → `Ok` and the timer tone keep the theme colour and must not redraw.
2026-12-06 – Logo (S15): art lives in `assets/brand/logo.txt` (not in the PRO file): fixed colours (`X = #RRGGBB` or `#RRGGBB/AA`), `.` transparent, blocks `=== <name> <n>x<n>` with `n` in 16/20/24/32; larger sizes come from `grids::fit` / `grids::place` (48 = 24x2, 64 = 32x2, 256 = 32x8); parse errors reuse `Error::Grid`.
2026-12-06 – Logo (S15): `assets/app.ico` has 16/20/24/32/48/64 as 32-bit BGRA DIB and 256 as PNG, written with std only by `examples/make_logo.rs` (deterministic, run by hand, never by build or CI); this replaces the placeholder "TP" ico of S9-T1.
2026-12-06 – Logo (S15): the social preview is the 32 px grid x12 on the panel `202020`, opaque, no text (the pixel font has digits only).
2026-12-06 – Logo (S15): README shows the logo and `docs/banner.jpg` (an illustration of the five shape icons, not a screenshot); a real tray screenshot stays an optional manual follow-up.
2026-12-06 – Cleanup (S15): `tools/render_grids.py` is kept (reference cited by the grid tests); resolved items of `docs/questions.md` are dropped because their outcomes are in SPEC, this file and the task files (shapes: `icon_style`, `[colors.*]`, thresholds; «–» when a value does not fit; size choice `set x k`; no timer accent, no hysteresis).
2026-12-06 – Menu (S16): the item is «О программе» without an ellipsis (Windows guideline: «…» means more input is needed; About only shows information).
2026-12-06 – Logo (S15): the manual checks of stage 15 passed (user); README tweaks are deferred to a later docs change; stage 15 is closed.
2026-12-06 – Menu (S16): the menu is a pure tree `tray::MenuEntry` (item, separator, submenu; mark none/check/radio; optional bitmap) turned into HMENUs by `OwnedMenu::build` with `InsertMenuItemW`; `app::menu` builds the tree and gets bitmaps through a closure, so the structure is tested without GDI.
2026-12-06 – Menu (S16): radio items are `MFT_RADIOCHECK` with `MFS_CHECKED` set through `MENUITEMINFOW`, not `CheckMenuRadioItem`, which clears the radio type of the other items; `MNS_CHECKORBMP` is not set, so check marks and bitmaps get separate columns.
2026-12-06 – Menu (S16): `MenuCommand::Toggle(Metric)` covers all five icons; `Shapes` / `Digits` are two radio commands; ids (not persisted) 1 Exit, 2/3/9/10/11 Toggle cpu/ram/gpu/mouse/timer, 4 Stopwatch, 5 Reset, 6 Autostart, 7 Shapes, 8 Digits, 12 About, 100+ Countdown.
2026-12-06 – Menu (S16): `config.icons.<m>` is what the user wants (menu check state); a slot is shown when it is wanted and its source is available (CPU, RAM, timer always; GPU when a GPU source exists; mouse after the first non-`Absent` update); the «last visible icon» rule counts shown slots.
2026-12-06 – Menu (S16, Q-M3): if `cpu`, `ram` and `timer` are all `false`, `Config::clamped` sets `timer = true` (logged by the clamp WARN) – GPU and mouse may never appear and a start with no icon has no menu to exit from.
2026-12-06 – Menu (S16, Q-M4): the countdown-end notification goes through the first visible icon when the timer icon is hidden.
2026-12-06 – Menu (S16, Q-M5): countdown items inside «Таймер ▸» read «5 мин», «10 мин» …; GPU and mouse items are not greyed when the source is absent; no guard against a second «О программе».
2026-12-06 – Menu (S16, Q-M1): icons only on «Значки» (CPU grid), «Таймер» (timer grid), «О программе» (logo) and the five «Значки» items (own grids); «Вид», «Автозапуск», «Выход» have none (SPEC FR-13 AC3 reworded).
2026-12-06 – Menu (S16, Q-M2): menu bitmaps always use the light grid colours (`theme::grid_colors(Some(1), ..)`, `[colors.light]` overrides included) because the standard Win32 menu is light in both themes; neutral look: `Tone::Ok` at level 100, the timer Flat in `Tone::Timer`, the first logo mark.
2026-12-06 – Menu (S16): bitmaps are 32 bpp top-down DIB sections with premultiplied alpha (`render::bitmap_from_pixels`), owned by a cache in `State` (`MenuIcons`, key = size and light colours, rebuilt on change, new ones made before the old are deleted); the menu is destroyed after each popup, the bitmaps are not (a menu does not own them). A failure leaves that entry text-only and logs one ERROR per rebuild.
2026-12-08 – Menu (S16): the manual checks of stage 16 passed (user); stage 16 is closed.
