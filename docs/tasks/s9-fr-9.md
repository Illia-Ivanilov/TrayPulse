# Stage 9 – Release 0.1 (FR-9, NFR-1–5)

Source: `docs/SPEC.md` FR-9 AC1–AC4, §1 success criteria, §3 (one exe, no installer, static CRT), §7 NFR-1–NFR-5 and Security (`asInvoker`, PerMonitorV2), §8 "MVP is done when", §9 Stages (row 9: all "MVP is done when" items ticked). Deferred manual items from earlier stages: `s6-fr-6.md` (Sandbox check of FR-6 AC1/AC5, one-hour number), `s7-fr-7.md` S7-T8 (one-hour number), `s8-fr-8.md` "One-hour numbers to collect".

Starting point (`feat/fr-9-release` at 3638643):
- `Cargo.toml`: `version = "0.1.0"`, release profile `lto = "fat"`, `panic = "abort"`, `strip = true`; build-dependency `embed-manifest 1.5.1` only. `.cargo/config.toml` sets `+crt-static` for `x86_64-pc-windows-msvc` (NFR-3).
- `build.rs`: `embed_manifest(new_manifest("traypulse").dpi_awareness(PerMonitorV2).requested_execution_level(AsInvoker))` when `CARGO_CFG_WINDOWS` is set. No icon, no version resource. No automated check of the embedded manifest exists (FR-1 checked it by hand).
- `.github/workflows/ci.yml` exists (`windows-latest`, fmt + clippy + test, same as the check command) and has **no** `permissions:` block, so its token gets the repository default. No `release.yml`.
- `README.md` is one line (`# TaskBar Windows`). No icon asset in the repo (`target/icons/*.png` are dumps, not committed). No `tests/` folder.
- `windows` features already include `Win32_System_LibraryLoader` and `Win32_Storage_FileSystem` (resource and version-info APIs; the coder verifies the exact module of `GetFileVersionInfoW` / `VerQueryValueW` / `FindResourceW` against the `windows` 0.62.2 source or Context7 before use).

## Decisions from the user (2026-11-26) – these override the text below

- **Q1**: exe resources (icon + manifest) go through one `winresource` build-dependency (`default-features = false`); `embed-manifest` is removed. The manifest is set with `set_manifest` (asInvoker, PerMonitorV2). Verify the embedded manifest with `mt.exe` and by checking that PerMonitorV2 and asInvoker take effect. Fallback if it does not work: option (a), keep `embed-manifest` next to `winresource`.
- **Q2**: `assets/app.ico` (not `traypulse.ico`) is a temporary placeholder drawn by our renderer, sizes 16/20/24/32/48/256. The user replaces it with a logo later, no code change (so `build.rs` only references the path).
- **Q3, Q4 and the big checks**: the user will use the program by hand for now, so no big tests in this stage for the time being: Sandbox, Windows 10, one-hour and one-week runs in S9-T5 stay open and are postponed; they do not block S9-T1..T4. The tag `v0.1.0` is not pushed until the user says so.

Out of this stage (do not add): installer, MSIX/winget/Store, code signing, `cargo-deny` (stage 12), auto-update, crash reporting, any new feature or source, a CI matrix or caching changes beyond `permissions`.

## Branch

One branch `feat/fr-9-release`, one MR, estimated ~250–350 changed lines (mostly README and the integration test), plus the binary `.ico`.

## Tasks

### S9-T1 – Exe icon asset (depends on Q2)
- **Files**: `assets/app.ico` (new, binary). If Q2 = (a): also `examples/make_ico.rs` (writes the `.ico`), `docs/decisions.md`.
- **What**: one multi-size `.ico` (16, 20, 24, 32, 48, 256 px: six sizes) committed under `assets/`. With Q2 (a) the existing renderer draws a fixed glyph and `make_ico` writes the ICO file once; the generated file is committed, the build never regenerates it.
- **Tests**: Q2 (a): unit test in the example (or `render.rs` helper test) that the ICO header lists the six sizes and each entry offset/size lies inside the file. Q2 (b)/(c): none; the file is checked by S9-T2's test and by hand.
- **Done**: file committed; check command green; user looked at the icon in Explorer (check by hand).
- **Covers**: FR-9 AC1 (asset part).
- **Depends on**: Q2.

### S9-T2 – `winresource` in `build.rs`: icon + version resource; automated resource check
- **Files**: `Cargo.toml` (`[build-dependencies] winresource`, see Q1), `Cargo.lock`, `build.rs`, `tests/fr_9_resources.rs` (new), `docs/decisions.md`.
- **What**:
  - `build.rs`: inside the existing Windows branch, `winresource::WindowsResource::new()` + `set_icon("assets/app.ico")` + `compile()`; error -> `panic!` with the message, same style as today. Version strings and `FILEVERSION`/`PRODUCTVERSION` come from `CARGO_PKG_VERSION` by default (verified in winresource docs via Context7: `new()` seeds them from Cargo env). `FileDescription` defaults to `CARGO_PKG_NAME` (`traypulse`); Windows shows it in Task Manager and in Settings › taskbar › other tray icons, so set it to `TrayPulse` (small decision, one line in decisions.md). The manifest goes through `set_manifest` (same content as embed-manifest produced, asInvoker + PerMonitorV2); `embed-manifest` is removed (Q1 decision). `cargo:rerun-if-changed=assets/app.ico`.
  - `tests/fr_9_resources.rs` (integration test, runs in CI on Windows): opens `env!("CARGO_BIN_EXE_traypulse")` as a data file (`LoadLibraryExW` with `LOAD_LIBRARY_AS_DATAFILE | LOAD_LIBRARY_AS_IMAGE_RESOURCE`, freed on drop) and checks:
    - `fr_9_ac1_exe_has_icon` – an `RT_GROUP_ICON` resource exists.
    - `fr_9_ac1_version_matches_cargo` – `VS_FIXEDFILEINFO` from `GetFileVersionInfoW` + `VerQueryValueW("\\")` has major/minor/patch = `CARGO_PKG_VERSION_MAJOR/MINOR/PATCH`; `FileDescription` string = `TrayPulse`.
    - `fr_9_manifest_as_invoker_per_monitor_v2` – `RT_MANIFEST` id 1 text contains `asInvoker` and `PerMonitorV2` (NFR-3, Security; guards against winresource and embed-manifest clashing).
- **Done**: check command green locally and in CI; `cargo build --release` produces an exe whose Explorer "Details" tab shows version 0.1.0 and the icon.
- **Covers**: FR-9 AC1; NFR-3 (`asInvoker`) as a regression test.
- **Depends on**: S9-T1, Q1.

### S9-T3 – `release.yml` on tag `v*`; explicit read-only token in `ci.yml`
- **Files**: `.github/workflows/release.yml` (new), `.github/workflows/ci.yml` (one `permissions` block).
- **What**:
  - `release.yml`: `on: push: tags: ['v*']`; `permissions: contents: write` (top level, the only workflow with it); job on `windows-latest`: `actions/checkout` (same major as ci.yml), the check command steps are not repeated (CI already ran on `develop`/`main`), `cargo build --release`, then `gh release create "$env:GITHUB_REF_NAME" target/release/traypulse.exe --verify-tag` with `GH_TOKEN: ${{ github.token }}`. Release notes text is the human's choice (`--generate-notes` or `--notes-file`), coder picks `--generate-notes` and records it in decisions.md.
  - `ci.yml`: add `permissions: contents: read` so "contents: write only in release.yml" holds regardless of repository defaults.
- **Tests**: none runnable from the terminal (YAML is checked by GitHub). Verification: CI run of this branch's PR stays green with the new `permissions` block (proves ci.yml is valid); `release.yml` is verified by the first tag (check by hand, after merge, by the human).
- **Done**: PR CI green; YAML reviewed; `grep contents: write .github` hits only `release.yml`.
- **Covers**: FR-9 AC2.
- **Depends on**: S9-T2 (the release exe must carry icon and version).

### S9-T4 – README
- **Files**: `README.md`, `docs/screenshot.png` (placeholder reference only; the user adds the real image, see check by hand).
- **What** (English, per CLAUDE.md "docs are English"; Russian menu item names quoted as they appear in the UI):
  - Title `TrayPulse`, one-paragraph description (four metric icons + timer, no admin, no drivers, no network).
  - Screenshot: `![TrayPulse in the tray](docs/screenshot.png)` with a TODO comment until the user commits the image.
  - Install: download `traypulse.exe` from GitHub Releases, put it in any folder (e.g. `%LOCALAPPDATA%\Programs\TrayPulse`), run; autostart via the «Автозапуск» menu item (it stores the current path, so move the exe first); uninstall = untick «Автозапуск», exit, delete the exe and `%APPDATA%\traypulse`, `%LOCALAPPDATA%\traypulse`.
  - Limits of 0.1 (FR-9 AC3): mouse battery only for the Hellyberry HM47 Pro through its 2.4 GHz dongle (±10 %, protocol undocumented); GPU temperature from D3DKMT, verified on NVIDIA only, icon hidden if no adapter reports it; no CPU temperature; Russian UI only; Windows 10/11 x64.
  - SmartScreen: the exe is not signed, so Windows may show "Windows protected your PC" – «Подробнее» / "More info" › "Run anyway"; some antivirus tools may also warn about programs that write to the `Run` key (risk from `s8-fr-8.md`).
  - Pinning tray icons: Windows 11 Settings › Personalization › Taskbar › Other system tray icons › turn on `TrayPulse` (each icon is listed separately); Windows 10: Settings › Personalization › Taskbar › "Select which icons appear on the taskbar"; or drag icons from the overflow flyout onto the taskbar.
  - Files: config `%APPDATA%\traypulse\config.toml` (keys from FR-8), log `%LOCALAPPDATA%\traypulse\traypulse.log`; nothing leaves the machine.
  - Build from source: `cargo build --release` (MSVC toolchain + Windows SDK).
- **Tests**: none (docs). Verification: every config key named in README exists in `src/config.rs` (reviewer greps); links resolve on GitHub.
- **Done**: README reviewed by the user; exact Windows 10/11 menu paths confirmed by hand (they cannot be verified from the terminal).
- **Covers**: FR-9 AC3.
- **Depends on**: S9-T2 (FileDescription name used in the pinning section).

### S9-T5 – Release manual check list and "MVP is done when" (closes stage 9)
- **Files**: this file (tick boxes), `docs/decisions.md` (numbers and results), `docs/SPEC.md` §8 (tick the "MVP is done when" boxes only after the user confirms each), `docs/questions.md` (only if something fails).
- **What**: the user runs the list below on the release exe built by `release.yml` (or `cargo build --release` before the first tag); the coder records results. Any failure becomes a question and a new task, not a fix inside this one.
- **Tests**: none new.
- **Done**: user confirmed every item; all seven "MVP is done when" boxes ticked.
- **Covers**: FR-9 AC4, NFR-1, NFR-2, NFR-3, NFR-4, NFR-5; deferred items of stages 6, 7, 8.
- **Depends on**: S9-T1..S9-T4; the one-week item runs in parallel and may close after the MR is merged (see Q4).

## Check by hand (the stage is not closed without the user's confirmation)

Exe and release (FR-9 AC1, AC2):
- [ ] Explorer › Properties › Details of the release exe: file and product version 0.1.0, description `TrayPulse`; the exe icon is visible in Explorer and Task Manager and looks right at 100 % and 200 % scale.
- [ ] After merge to `develop` → `main`, the human pushes tag `v0.1.0` (must equal `Cargo.toml` version): the release workflow is green and the GitHub release has `traypulse.exe` attached; the downloaded file runs.
- [ ] README screenshot committed and shown on GitHub; menu paths for pinning checked on Windows 11 (and Windows 10 if available).

Windows Sandbox, release exe (FR-9 AC4, NFR-3, deferred FR-6 AC1/AC5):
- [ ] Copy only `traypulse.exe` into a fresh Sandbox (no Rust, no VC++ Redistributable): it starts without a UAC prompt and without "missing VCRUNTIME140.dll" (static CRT).
- [ ] SmartScreen behaviour for the downloaded (Mark-of-the-Web) exe matches the README text.
- [ ] No adapter with a temperature in Sandbox: no GPU icon, no dialog, exactly one INFO line about the disabled GPU source in `%LOCALAPPDATA%\traypulse\traypulse.log` (FR-6 AC1, AC5; skipped at stage 6).
- [ ] No dongle in Sandbox: no mouse icon, one INFO line (FR-7 AC6).
- [ ] CPU, RAM, timer icons work; menu opens; «Автозапуск» toggles the `Run` value; «Выход» removes all icons.
- [ ] `config.toml` is created in the Sandbox `%APPDATA%` the first time the CPU or RAM icon is shown or hidden in the menu.

One-hour measurement, release exe, real PC with GPU and dongle (NFR-1, NFR-2; deferred S6-T6, S7-T8, S8-T8):
- [ ] After one hour: Private Bytes ≤ 10 MB, idle CPU < 0.5 % (Process Explorer or `Get-Process traypulse` `PrivateMemorySize64` and CPU delta), handle count and GDI objects flat (Task Manager columns); numbers in `docs/decisions.md`. One run covers stages 6, 7 and 8 because the release exe contains all sources; record it against each.

"MVP is done when" (SPEC §8):
- [ ] Private Bytes ≤ 10 MB after an hour, CPU at idle < 0.5 % (the measurement above).
- [ ] `taskkill /f /im explorer.exe` and restart: all icons return by themselves.
- [ ] Digits readable at 100 %, 150 %, 200 %, light and dark theme (NFR-4; re-check with the release exe).
- [ ] Mouse battery matches `battery.py`; green on the dock; «–» when asleep or the dongle is unplugged, no crash.
- [ ] No adapter with a temperature: GPU icon hidden (Sandbox item above).
- [ ] Works on clean Windows 11 (Sandbox) and clean Windows 10 without admin rights (see Q3).
- [ ] A week of daily use (autostart on) without crashes; Private Bytes, handles and GDI objects noted on day 1 and day 7 do not grow; the log has no panic lines (NFR-5).

## Acceptance coverage

| AC | Automated | Manual |
| --- | --- | --- |
| FR-9 AC1 | S9-T2 (`fr_9_ac1_exe_has_icon`, `fr_9_ac1_version_matches_cargo`); S9-T1 ICO header test if Q2 (a) | S9-T5 (Explorer Details, icon look) |
| FR-9 AC2 | – (CI validates ci.yml only) | S9-T5 (first tag) |
| FR-9 AC3 | – | S9-T4 review, S9-T5 |
| FR-9 AC4 | – | S9-T5 (Sandbox, MVP list) |
| NFR-1, NFR-2 | – | S9-T5 (one hour) |
| NFR-3 | S9-T2 (`fr_9_manifest_as_invoker_per_monitor_v2`) | S9-T5 (Sandbox, no VC++ Redistributable) |
| NFR-4 | earlier stages (GDI leak test) | S9-T5 |
| NFR-5 | – | S9-T5 (one week) |

## Open questions and risks

Q1 – New build-dependency `winresource`
Problem: FR-9 AC1 names `winresource`, but CLAUDE.md requires approval for every new dependency. It is a build-dependency only (no runtime memory or CPU cost); its default `toml` feature pulls a TOML parser into the build script to read `[package.metadata.winresource]`, which we do not need. It also needs `rc.exe` from the Windows SDK (present with the MSVC toolchain and on `windows-latest`). The manifest is already embedded by `embed-manifest`.
Options (pros/cons):
- (a) Add `winresource` with `default-features = false`, keep `embed-manifest` for the manifest. Pro: matches the spec, existing manifest code untouched, smallest change. Con: two build-dependencies that both link a `.res`; a clash would show as a duplicate-resource link error, and the S9-T2 manifest test guards it.
- (b) Add `winresource` and move the manifest into it (`set_manifest`), drop `embed-manifest`. Pro: one build-dependency. Con: rewrites the FR-1 manifest code; the manifest XML becomes hand-written text in the repo.
- (c) `embed-resource` + a hand-written `.rc`. Con: not what the spec names; more files.
Recommendation: (a).
What is blocked: S9-T2 (and S9-T3, S9-T4 behind it).

Q2 – Source of the exe icon
Problem: the repository has no icon file; the tray icons are drawn at runtime and say nothing about the exe. `winresource` needs a `.ico` file.
Options (pros/cons):
- (a) Generate it with the existing renderer: `examples/dump_icons.rs` writes `assets/traypulse.ico` (e.g. «TP» or a pulse-like glyph, white on a coloured square) in 16/24/32/48/256 px; the generated file is committed. Pro: no external tool, reproducible, consistent look with the tray digits. Con: ~60 lines of ICO-writing code in the example; a 256 px GDI-drawn glyph looks plain.
- (b) The user supplies a `.ico` (drawn or from a licensed icon set). Pro: no code, best look. Con: blocked until the file exists; licence must allow redistribution.
- (c) Use one of the dumped tray PNGs converted by hand (any ICO converter). Pro: fast. Con: not reproducible, depends on an outside tool.
Recommendation: (b) if you already have an icon you like; otherwise (a).
What is blocked: S9-T1, then S9-T2.

Q3 – Clean Windows 10 check
Problem: "MVP is done when" requires clean Windows 10 and Windows 11 without admin rights. Windows Sandbox only gives the host's Windows 11 build.
Options (pros/cons):
- (a) A Windows 10 VM (Hyper-V, Microsoft's evaluation image) under a standard user. Pro: real check. Con: an hour of setup.
- (b) Another Windows 10 PC. Pro: real hardware. Con: may not be available.
- (c) Accept Windows 11 Sandbox only and record Windows 10 as unverified in decisions.md and the README limits. Con: an MVP box stays unticked or is ticked with a caveat (scope decision, needs your approval).
Recommendation: (a) or (b) if available, else (c) with an explicit note.
What is blocked: ticking that MVP item in S9-T5 only; no code.

Q4 – One-week item vs. the MR
Problem: NFR-5 (one week without crashes or growth) cannot finish inside a short task; stage 9 is "done" only when all MVP items are ticked.
Options (pros/cons):
- (a) Merge the MR after S9-T1..T4 and the Sandbox/one-hour checks; tag `v0.1.0` after the week passes. Pro: the release is what was used for a week. Con: the release waits a week.
- (b) Tag `v0.1.0` right after merge, record the week as a follow-up. Con: releases before NFR-5 is proven.
Recommendation: (a); the week runs on the `cargo build --release` exe of the merged `develop`, which is byte-for-byte what the tag builds from the same commit.
What is blocked: the tag and the final tick in S9-T5; nothing in code.

Risks:
- `rc.exe` lookup: winresource finds the newest Windows Kits root through the registry; if the local SDK is missing or odd, the build fails locally but CI still works. Fix is installing the SDK, not code.
- `gh release create` needs the tag to exist on the remote and `contents: write`; a tag pushed from a branch other than `main` also triggers it. Human process: tag only on `main` (README / release checklist line).
- Tag/version mismatch (`v0.1.1` tag on a `0.1.0` crate) is not checked by the workflow (not in the spec); covered by the check-by-hand item.
- Unsigned exe: SmartScreen reputation warnings are expected; code signing is not in scope.
- The Settings › "Other system tray icons" list shows `FileDescription` and the exe icon, so S9-T2's `TrayPulse` description changes how existing pinned entries are named; pins are per exe path and should survive, check by hand.
- `strip = true` and `lto = "fat"` do not remove resources; the S9-T2 test runs on the debug exe in CI, so the release exe is checked by hand (Explorer Details).

Status of Q3 and Q4 (2026-12-03): RESOLVED. Q3: Windows 11 only, Windows 10 recorded as unverified. Q4: variant (a), tag v0.1.0 set after the week of use. See `docs/decisions.md`.
