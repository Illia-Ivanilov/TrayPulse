# Stage 2 – Skeleton (FR-1.1, FR-1.2, FR-1.3)

Source: `docs/SPEC.md` FR-1, §7 NFR, §8 Testing, §9 Stages (row 2).
Starting point: `src/main.rs` is an empty `main()` with `windows_subsystem` set for release; `Cargo.toml` has no dependencies; CI runs the check command on `windows-latest`.

Out of this stage (do not add): 1 s timer and polling (stage 4), drawn digits and DPI-sized icons (stage 3), `WM_APP + 2` and the BLE thread (stage 7), config file (stage 8), more menu items than «Выход».

## Branches (size)

Estimated total is ~650 changed lines, over the 400–500 limit, so the stage ships as two MRs:

| MR | Branch | Tasks | Est. lines |
| --- | --- | --- | --- |
| 1 | `feat/fr-1-1-single-instance` | S2-T1, S2-T2 | ~250 |
| 2 | `feat/fr-1-2-tray-skeleton` (from `develop` after MR 1 is merged) | S2-T3, S2-T4, S2-T5 | ~400 |

## Tasks

### S2-T1 – Single instance, manifest, error enum (done, 092e48a)
- **Files**: `Cargo.toml` (dependency `windows` with only the needed features, e.g. `Win32_Foundation`, `Win32_System_Threading`; build-dependency `embed-manifest`), `build.rs` (new), `src/error.rs` (new), `src/main.rs`.
- **What**:
  - `build.rs` embeds a manifest with PerMonitorV2 DPI awareness and `asInvoker` via `embed-manifest`.
  - `src/error.rs`: the crate's one `Error` enum with `Display` and `From<windows::core::Error>` (grows in later tasks).
  - In `main.rs`: RAII `SingleInstance` around the named mutex. `acquire(name) -> Result<Option<SingleInstance>, Error>`: `CreateMutexW`, then `GetLastError() == ERROR_ALREADY_EXISTS` means `None`. `Drop` calls `CloseHandle`. The name `Local\traypulse-single-instance` is passed in by `main` (tests use their own names). `main` returns silently when `None`.
  - Verify `CreateMutexW` / `GetLastError` signatures in the `windows` crate docs (Context7) before writing.
- **Tests (unit, `#[cfg(test)]` in `main.rs`)**, mutex names include `std::process::id()` and the test name so parallel tests do not collide:
  - `fr_1_1_second_acquire_reports_existing` – first `acquire` gives `Some`, second with the same name gives `None` (a named mutex reports `ERROR_ALREADY_EXISTS` inside one process too).
  - `fr_1_1_mutex_released_on_drop` – after dropping the first guard, `acquire` gives `Some` again.
- **Done**: check command green; `cargo build` embeds the manifest.
- **Covers**: FR-1.1 AC1 (logic; the "no icon" half is checked by hand after S2-T3), "Also at this stage": manifest, RAII for the mutex.
- **Depends on**: –
- **Check by hand**: Task Manager → Details → "DPI awareness" column shows "Per-monitor (v2)"; the exe starts without a UAC prompt.

### S2-T2 – File logger and panic hook (done, b323e1c)
- **Files**: `src/log.rs` (new), `src/main.rs`, `Cargo.toml` (one more `windows` feature for `GetLocalTime` if used).
- **What**:
  - Log file `%LOCALAPPDATA%\traypulse\traypulse.log` (path from the `LOCALAPPDATA` environment variable); directory created if missing; lines appended.
  - Pure `format_line(time, level, msg) -> String` (local time from `GetLocalTime`, formatted `YYYY-MM-DD HH:MM:SS LEVEL msg`).
  - A writer that takes the file path as an argument, so tests use a temp folder (`std::env::temp_dir()` + unique subfolder), never the real `LOCALAPPDATA`.
  - Logging failures (no env var, read-only folder) are swallowed: the program must not fail because of the log.
  - Panic hook (`std::panic::set_hook`) writes payload and location through the logger; installed first thing in `main`, before the mutex. Pure `format_panic(payload, location) -> String`. Release uses `panic = "abort"`; the hook still runs before abort.
  - `main` logs a failed mutex/`Error` instead of exiting silently with no trace.
- **Tests (unit, in `log.rs`)**:
  - `log_format_line_has_time_level_message` – fixed time fields in, exact string out.
  - `log_format_panic_with_and_without_location`.
  - `log_appends_lines_to_file_in_temp_dir` – two writes, file has two lines; directory is created.
  - `log_write_to_unwritable_path_does_not_panic`.
- **Done**: check command green; running the debug exe creates the log file with a start line.
- **Covers**: "Also at this stage": file logger and panic hook.
- **Depends on**: S2-T1 (error enum, `windows` dependency).
- **Check by hand**: after one run, `%LOCALAPPDATA%\traypulse\traypulse.log` exists and has a start line.

### S2-T3 – Hidden window, message loop, static tray icon (done, 99e9672)
- **Files**: `src/main.rs` (window class, hidden top-level window, `GetMessageW` loop), `src/tray.rs` (new), `Cargo.toml` (features `Win32_UI_WindowsAndMessaging`, `Win32_UI_Shell`, `Win32_System_LibraryLoader` as needed).
- **What**:
  - Hidden top-level window (not `HWND_MESSAGE`, see FR-1.2), never shown.
  - `tray.rs`: `add(hwnd, id, icon, tip)` and `delete(hwnd, id)` over `Shell_NotifyIconW` with `NIM_ADD` + `NIM_SETVERSION` (`NOTIFYICON_VERSION_4`), callback message `WM_APP + 1`, own `uID` per icon. Icon ids kept in one slice/const list in the caller so later stages add entries.
  - RAII `OwnedIcon` (`Drop` → `DestroyIcon`). The static icon is `CopyIcon(LoadIconW(None, IDI_APPLICATION))`, an owned copy that may be destroyed (a shared `LoadIconW` handle must not be). Verify on learn.microsoft.com.
  - Tooltip text comes from the resource module (see Q1), e.g. `traypulse`.
  - `NIM_DELETE` for every icon on `WM_DESTROY`, then `PostQuitMessage(0)`. (No menu yet; closing is via the debugger / Task Manager until S2-T5.)
- **Tests (unit)**:
  - `fr_1_2_owned_icon_destroyed_on_drop` – `CopyIcon` of a stock icon, drop it, `GetIconInfo` on the old handle fails.
  - `fr_1_2_tip_fits_sz_tip` – the tooltip writer truncates to `szTip` (128 UTF-16 units incl. NUL) instead of panicking; tested with a short and an over-long string. (Pure helper that copies `&str` into `[u16; 128]`; reused by FR-4 AC2.)
- **Done**: check command green; `cargo run` shows one icon.
- **Covers**: FR-1.2 AC2, FR-1.1 AC1 (second copy adds no icon), "Also": RAII for `HICON`.
- **Depends on**: S2-T2.
- **Check by hand**: icon appears on start (FR-1.2 AC2); starting a second copy adds no second icon and the second process exits (FR-1.1 AC1).

### S2-T4 – Re-add icons on `TaskbarCreated` (done, 3dfb018)
- **Files**: `src/main.rs` (window procedure), `src/app.rs` (new, small).
- **What**:
  - `RegisterWindowMessageW("TaskbarCreated")` once at start; the id is stored with the app state.
  - Pure `classify(msg, wparam, lparam, taskbar_created) -> Option<Event>` in `app.rs`; at this task it knows `Event::TaskbarCreated`. The window procedure calls it and, on `TaskbarCreated`, calls `tray::add` again for every icon id.
- **Tests (unit, in `app.rs`)**:
  - `fr_1_2_taskbar_created_message_maps_to_readd` – registered id in, `Some(Event::TaskbarCreated)` out.
  - `fr_1_2_unrelated_message_is_ignored` – e.g. `WM_PAINT` gives `None`.
- **Done**: check command green.
- **Covers**: FR-1.2 AC1 (logic; the real restart is manual).
- **Depends on**: S2-T3.
- **Check by hand**: `taskkill /f /im explorer.exe`, then `start explorer.exe` → the icon returns without user action (FR-1.2 AC1).

### S2-T5 – Context menu and «Выход» (done, 6fd6cef)
- **Files**: `src/app.rs`, `src/tray.rs`, `src/main.rs`, resource module for UI texts (see Q1).
- **What**:
  - `MenuCommand` enum with `Exit`; `MenuCommand::from_id(u16) -> Option<MenuCommand>`.
  - `classify` learns: `WM_APP + 1` with `LOWORD(lparam) == WM_CONTEXTMENU` (version 4: event in the low word, icon id in the high word, anchor in `wparam`) → `Event::ShowMenu { x, y }`; `WM_COMMAND` → `Event::Command(MenuCommand)`.
  - RAII `OwnedMenu` (`Drop` → `DestroyMenu`). Menu built on demand with one item «Выход» (text from the resource module).
  - `SetForegroundWindow(hwnd)` before `TrackPopupMenu`, so a click outside closes the menu. Check learn.microsoft.com remarks for `TrackPopupMenu` (posting `WM_NULL` afterwards) and follow what the docs say.
  - `Exit`: `NIM_DELETE` for every icon, `DestroyWindow`, loop ends; the mutex guard drops last.
- **Tests (unit)**:
  - `fr_1_3_menu_command_from_id` – the exit id gives `Exit`; unknown id gives `None`.
  - `fr_1_3_context_menu_callback_maps_to_show_menu` – `WM_APP + 1` with `WM_CONTEXTMENU` in the low word and coordinates in `wparam`.
  - `fr_1_3_wm_command_maps_to_exit`.
  - `fr_1_3_owned_menu_destroyed_on_drop` – `CreatePopupMenu`, drop, `IsMenu` is false.
- **Done**: check command green.
- **Covers**: FR-1.3 AC1, AC2, AC3; "Also": RAII for `HMENU`, menu command enum.
- **Depends on**: S2-T4.
- **Check by hand**: right click opens the menu, click outside closes it (AC1); «Выход» removes the icon at once, no ghost icon after hovering the tray (AC2); Private Bytes < 5 MB in Task Manager / Process Explorer (AC3).

## Acceptance coverage

| AC | Automated | Manual |
| --- | --- | --- |
| FR-1.1 AC1 | S2-T1 | S2-T3 |
| FR-1.2 AC1 | S2-T4 (classify) | S2-T4 |
| FR-1.2 AC2 | – | S2-T3 |
| FR-1.3 AC1 | S2-T5 (classify) | S2-T5 |
| FR-1.3 AC2 | S2-T5 (command enum) | S2-T5 |
| FR-1.3 AC3 | – | S2-T5 |
| RAII mutex / HICON / HMENU | S2-T1 / S2-T3 / S2-T5 | – |
| Manifest | – | S2-T1 |
| Logger, panic hook | S2-T2 | S2-T2 |

## Open questions and risks

Q1 (blocks nothing; default applies unless you object)
Problem: where the Russian UI texts live ("resource file", NFR-6).
Options: (a) Rust module `src/text.rs` with `const` strings – simplest, compile-time checked, no extra build step; (b) Win32 `.rc` STRINGTABLE + `LoadStringW` – a "real" resource, but needs an rc compiler step in `build.rs` and runtime loading.
Recommendation: (a); record in `docs/decisions.md`.
What is blocked: S2-T3 tooltip and S2-T5 menu text pick a location.

Q2
Problem: the log file has no size limit; NFR-5 asks for a week without growth, and the spec says nothing about rotation.
Options: (a) no limit for stage 2 (only errors and start lines are logged, growth is tiny); (b) truncate at start when larger than a configurable size – config does not exist until stage 8.
Recommendation: (a) now; revisit at stage 8/9 if the file grows.
What is blocked: nothing.

Q3
Problem: new dependencies `windows` and `embed-manifest` (build-dependency). Both are named in SPEC §10 default decisions, so this plan treats them as approved; approving the plan confirms it.
What is blocked: S2-T1.

Risks:
- `GetLastError` must be read right after `CreateMutexW`; the `windows` crate may surface it differently than raw Win32. The coder verifies via Context7.
- Hidden icons: Windows 11 puts new icons in the overflow; manual checks may need the overflow opened. The pin hint is a spec risk item with no stage assigned; not planned here.
- Mutex tests depend on a named kernel object; unique names per test keep them deterministic on CI.
- Memory: the `windows` crate is bindings only; Private Bytes < 5 MB (FR-1.3 AC3) is checked by hand at the end of S2-T5.
