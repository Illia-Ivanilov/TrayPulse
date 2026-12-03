# Stage 8 – Settings and autostart (FR-8)

Source: `docs/SPEC.md` §3 (menu: toggle CPU and RAM icons, autostart; settings in one file under `%APPDATA%`, autostart via HKCU `Run`), FR-8 AC1–AC5, FR-4 ("saving the CPU/RAM checkboxes is FR-8"), FR-5 AC4 (timer list "from config"), §5 Data model (config: visible icons, timer durations, polling tunables; autostart value = quoted exe path), §7 NFR-1/NFR-2/NFR-3, §8 Testing (config round trip and clamping), §9 Stages (row 8), §10 Default decisions (`serde` + `toml`; `windows-registry`, HKCU Run).

Starting point (code on `develop` at 780f294):
- Constants left for this stage (docs/decisions.md 2026-11-25/26): `app::POLL_INTERVAL_MS = 1000`, `app::TIMER_MINUTES = [5, 10, 15, 25, 45, 60]`, `gpu::GPU_INTERVAL = 2 s`, `gpu::GPU_RETRY = 60 s`, `mouse::MOUSE_INTERVAL = 60 s`. Colours `theme::{WHITE, BLACK, CHARGE_DARK, CHARGE_LIGHT}`, drawing constants in `render.rs`, `timer::ICON_MAX`, mouse `VID/PID/USAGE*` are not tunables (see "What goes into config").
- `MenuCommand::from_id` bounds `Countdown(i)` by `TIMER_MINUTES.len()`; `menu_items([bool; 5])` reads `TIMER_MINUTES`; `State::timer_command` already validates the index with `.get(i)`.
- Visibility: `Slot.visible` mixes "user wants it" and "source available" (GPU hidden in `State::new` and shown by `set_gpu`; mouse shown by `mouse_to`). Menu has only «CPU»/«RAM» checkboxes (GPU Q2, mouse Q3 at stages 6/7: no checkbox; timer always visible, decisions.md 2026-11-25). Last visible icon cannot be hidden (`State::toggle` returns `None`).
- `main.rs` toggles in `wnd_proc` (`tray::add` on show, failure -> hidden again), reads visibility at `ShowMenu`. No `config.rs`. `Error` has `Windows`, `Gpu`, `Mouse`. `Cargo.toml`: `windows` 0.62.2 only (with `Win32_System_Registry`, used by `theme.rs`). Lock already has `windows-result 0.4.1`, `windows-strings 0.5.1`, `windows-link 0.2.1`.
- Test temp-folder pattern exists: `log.rs` `temp_dir(test)` = `%TEMP%\traypulse-test-<pid>-<test>`.

Out of this stage (do not add): a settings window, live reload of a hand-edited file, migrating the old `taskmon` folder, colours/fonts in the config, a device table for the mouse (stage 12), anything from FR-10 or "After MVP". No new crate besides the three below.

## User decisions (2026-11-26)

Q0-Q5 resolved, see "Open questions and risks". Summary: serde/toml/windows-registry approved; checkboxes only for CPU and RAM (S8-T6 removed); config also holds `gpu_interval_s` and `mouse_interval_s`; autostart enabled = Run value equals the current exe (case-insensitive, quotes ignored); menu text «Автозапуск».

## New dependencies (approved, Q0)

The spec pre-selects them (§10 Default decisions: Config = `serde` + `toml`; Autostart = `windows-registry`), so no alternative is planned, but CLAUDE.md still asks for an explicit yes (Q0).

```toml
serde = { version = "1", default-features = false, features = ["std", "derive"] }
toml = { version = "<current>", default-features = false, features = ["std", "parse", "display", "serde"] }
windows-registry = "<version that uses windows-result 0.4 / windows-strings 0.5>"
```

- Verified with Context7 (`/websites/rs_toml_toml`, `/microsoft/windows-rs`):
  - `toml::from_str<T: DeserializeOwned>(&str) -> Result<T, toml::de::Error>` needs features `parse` + `serde`; `toml::to_string<T: Serialize + ?Sized>(&T) -> Result<String, toml::ser::Error>` needs `display` + `serde`. Disabling the default features and naming these four drops nothing we use (`preserve_order` stays off).
  - `windows_registry::CURRENT_USER.create(path) -> Result<Key>` (opens or creates, read/write), `.open(path)` (read only); `Key::set_string(name, value)`, `Key::get_string(name)`, `Key` closes its handle in `Drop`. A missing value is an `Err` whose `code()` is `HRESULT_FROM_WIN32(ERROR_FILE_NOT_FOUND)` (`0x80070002`). `remove_value(name)` is in the crate's `key.rs`; the coder re-checks its exact signature in the downloaded source after `cargo fetch`.
- Version rule: `windows-registry` must resolve to the same `windows-result`/`windows-strings`/`windows-link` as `windows 0.62.2` (`cargo tree -d` shows no duplicates). Then `windows_registry::Result` errors are `windows::core::Error` and convert with `?` into the existing `Error::Windows`, and the crate adds only its own small code. Context7's master readme shows `0.100`; that line may target a newer `windows-core`, so pick by `cargo tree -d`, not by "latest".
- Size and memory (NFR-1): measured, not guessed. S8-T3 records in `docs/decisions.md` the release exe size on `develop` before stage 8 and after config is wired in, and Private Bytes one minute after start (PowerShell `(Get-Process traypulse).PrivateMemorySize64`); S8-T8 records the same after autostart and the one-hour numbers. Expectation: tens to a few hundred KB of code from `toml`/`serde`, near zero heap (the file is parsed once at start and written only on a menu change). If Private Bytes after one minute grows by more than 0.5 MB, stop and ask before continuing.
- No new `windows` features.

## What goes into config.toml

| Tunable | Today | Decision |
| --- | --- | --- |
| Visible icons | `Slot.visible`, not saved | config (AC1) |
| Timer durations | `TIMER_MINUTES` | config (AC1, FR-5 AC4 "list from config") |
| CPU/RAM poll interval | `POLL_INTERVAL_MS` | config (AC2 names "interval < 500 ms" as the clamping example; §5 "polling tunables") |
| GPU read interval, GPU re-init pacing, mouse poll/re-search interval | `GPU_INTERVAL`, `GPU_RETRY`, `MOUSE_INTERVAL` | config: `gpu_interval_s` (default 2, 1 ..= 60), `mouse_interval_s` (default 60, 10 ..= 600) (Q2, S8-T5). `GPU_RETRY` stays a constant (not in the Q2 decision) |
| Theme and charging colours, font, glyph sizes | `theme.rs`, `render.rs` | constants: they follow the Windows theme and were chosen by the user (stage 3, stage 7 Q1), not thresholds; a colour in config needs its own validation and is not in the spec (part of Q2) |
| Mouse VID/PID/usage, report ids | `mouse.rs` | constants: protocol facts, device table is stage 12 |
| Clamp bounds (500 ms etc.) | – | constants in `config.rs`: they validate the config, they are not themselves tunable |
| Autostart | – | **not** in config: the registry is the only truth (AC4) |

Proposed file (defaults; written only after the first menu change):

```toml
poll_interval_ms = 1000
timer_minutes = [5, 10, 15, 25, 45, 60]

[icons]
cpu = true
ram = true
```

`[icons]` has only `cpu` and `ram` (Q1). `gpu_interval_s = 2` and `mouse_interval_s = 60` are plain keys before the table. Out of range -> clamped plus one WARN log line (Q2); the pure clamp reports which keys it changed so `load` can log. The table goes last in the struct so plain keys serialize before it (round-trip test catches ordering problems).

Clamping (small decisions, recorded in `docs/decisions.md` in S8-T1):
- `poll_interval_ms`: 500 ..= 10 000 (lower bound from AC2; upper bound because the 1 s tick also refreshes the timer tooltip and drives GPU pacing).
- `gpu_interval_s`: 1 ..= 60; `mouse_interval_s`: 10 ..= 600.
- `timer_minutes`: each entry 1 ..= 999 (`timer::ICON_MAX`), at most `MAX_TIMERS = 10` entries (extra ones dropped), empty list -> default list. Order and duplicates kept as written.
- A value of the wrong type (`poll_interval_ms = "x"`, negative number) fails the whole parse -> treated as corrupt (AC2). Unknown keys are ignored (serde default), so an older exe reads a newer file.

## Design notes (binding for the coder)

- **Pure vs I/O**: `Config::default()`, `Config::clamped(self)`, `parse(&str)`, `to_toml(&Config)` are pure. `load(path, log)` / `save(path, &Config)` take the path as an argument; only `main.rs` calls `config::default_path()` (from the `APPDATA` variable, `None` if unset: defaults, saves skipped, one INFO line). Tests never call `default_path()` with the real environment: the pure helper `path_in(base: &Path) -> PathBuf` is tested instead.
- **load**: `NotFound` -> defaults, nothing logged, no file written. Read error other than `NotFound` -> defaults, ERROR logged, file left alone (it may be locked, not corrupt). Parse error (incl. invalid UTF-8) -> `fs::rename(path, path.with "config.toml.bad")`, defaults, ERROR line with the toml error text; a rename failure is logged too, still no crash. Result always goes through `clamped()`.
- **save**: `create_dir_all(parent)`, write `config.toml.tmp` in the same folder, `sync_all`, `fs::rename(tmp, path)`. On Windows `std::fs::rename` replaces an existing target (std docs: `MoveFileExW` with `MOVEFILE_REPLACE_EXISTING`); same for the `.bad` rename. Errors return `Error::Io`; the caller logs them, the program keeps running, no dialog.
- **Errors**: `Error::Io(std::io::Error)` with `From`, `Error::Config(&'static str)` (serialize failure). No `anyhow`/`thiserror`. The toml parse error is only formatted into the log line, not stored.
- **Menu ids for countdowns**: `MenuCommand::from_id` accepts `Countdown(i)` for `i < config::MAX_TIMERS` (classify stays pure, no state); `timer_command` ignores an index past the loaded list (already does via `.get`).
- **Where config lives at runtime**: `State` owns `config: Config` (spec §9: "state: config"); `main.rs` owns `Option<PathBuf>` for saving (a `thread_local` `Cell`-like next to `TASKBAR_CREATED`, or captured in `State`; coder's choice, no global mutable `static`). Save happens in `wnd_proc` after a toggle actually changed something; a refused toggle (last visible icon) saves nothing.
- **Autostart behind a trait**: `trait RunKey { fn get(&self) -> Result<Option<String>, Error>; fn set(&self, value: &str) -> Result<(), Error>; fn remove(&self) -> Result<(), Error>; }` for the value `traypulse` in `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`. `HkcuRun` is the only real implementation (thin, `windows-registry`); tests use a fake (`RefCell<Option<String>>`, plus a failing variant). Tests never open the real key. Pure helpers: `run_value(exe: &Path) -> String` (= `"\"<exe>\""`), `points_to(value: &str, exe: &Path) -> bool` (Q4).
- **Checkbox shows the registry**: the autostart state is read from `HkcuRun` each time the menu opens, never cached and never from config. A read error shows the item unchecked and logs once per menu open.

## Branches (size)

Three MRs, each under ~450 changed lines:
- `feat/fr-8-config` – S8-T1, S8-T2: the config module, not wired (module under `#[cfg_attr(not(test), allow(dead_code))]` like S6-T1/S7-T1).
- `feat/fr-8-settings` – S8-T3, S8-T4, S8-T5: config drives the app, icon choice is saved.
- `feat/fr-8-autostart` – S8-T7, S8-T8 (S8-T8 is also the manual check of the whole stage).

## Tasks

### S8-T1 – `config.rs`: struct, defaults, clamping, TOML text round trip
- **Files**: `Cargo.toml` (`serde`, `toml`), `Cargo.lock`, `src/config.rs` (new), `src/main.rs` (`mod config;`), `src/error.rs`, `docs/decisions.md`.
- **What**:
  - `#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)] #[serde(default)] pub struct Config { pub poll_interval_ms: u32, pub gpu_interval_s: u32, pub mouse_interval_s: u32, pub timer_minutes: Vec<u32>, pub icons: Icons }`; `Icons { cpu: bool, ram: bool }` also `#[serde(default)]` (a missing key inside `[icons]` keeps its default). `Default` = today's constants (1000, gpu 2, mouse 60, `[5, 10, 15, 25, 45, 60]`, all visible).
  - Bounds as `const`s: `MIN_POLL_MS = 500`, `MAX_POLL_MS = 10_000`, `MAX_TIMER_MIN = 999`, `MAX_TIMERS = 10`, `MIN_GPU_S = 1`, `MAX_GPU_S = 60`, `MIN_MOUSE_S = 10`, `MAX_MOUSE_S = 600`. `Config::clamped(self) -> Config` per "Clamping" above.
  - `pub fn parse(s: &str) -> Result<Config, toml::de::Error>` (= `toml::from_str` then `clamped`), `pub fn to_toml(c: &Config) -> Result<String, Error>`.
  - `Error::Io(std::io::Error)` + `From`, `Error::Config(&'static str)`; `Display` «io error: …», «config error: …».
  - decisions.md: clamp bounds; colours/render/protocol constants stay in code (pending Q2).
- **Tests (unit)**:
  - `fr_8_ac1_defaults_match_previous_constants` – 1000 ms, the six minutes, cpu/ram visible.
  - `fr_8_ac3_text_round_trip` – a non-default config (`750`, `[3, 90]`, cpu hidden) -> `to_toml` -> `parse` equals it; the default config too.
  - `fr_8_ac3_partial_file_gets_defaults` – `""`, only `poll_interval_ms = 2000`, only `[icons]\nram = false` each fill the rest from defaults.
  - `fr_8_ac2_out_of_range_clamped` – `poll_interval_ms = 10` -> 500, `= 999999` -> 10 000; `timer_minutes = [0, 5, 5000]` -> `[1, 5, 999]`; 12 entries -> first 10; `[]` -> default list.
  - `fr_8_ac2_wrong_type_is_error` – `poll_interval_ms = "fast"`, `= -1`, `timer_minutes = "5"`, garbage `[[[` -> `Err`.
  - `fr_8_unknown_keys_ignored` – extra `foo = 1` and `[bar]` parse.
  - `fr_8_io_and_config_error_display` (in `error.rs`).
- **Done**: check command green; behaviour unchanged (module unused outside tests).
- **Covers**: FR-8 AC1 (struct, `#[serde(default)]`, contents), AC2 (clamping), AC3 (round trip, partial file – text level).
- **Depends on**: Q0 (approved).

### S8-T2 – `config.rs`: path, load with `.bad`, atomic save
- **Files**: `src/config.rs`.
- **What**:
  - `pub fn path_in(base: &Path) -> PathBuf` = `base\traypulse\config.toml`; `pub fn default_path() -> Option<PathBuf>` = `path_in` of `std::env::var_os("APPDATA")`.
  - `pub fn load(path: &Path, mut log: impl FnMut(&str, &str)) -> Config` per Design notes (`NotFound`, other read error, corrupt -> `config.toml.bad`).
  - `pub fn save(path: &Path, c: &Config) -> Result<(), Error>` – temp file + `sync_all` + `fs::rename`.
- **Tests (unit, temp folder `%TEMP%\traypulse-test-<pid>-<name>` as in `log.rs`, removed at the end; never `APPDATA`)**:
  - `fr_8_ac1_path_in_base` – `path_in("C:\\x")` ends with `traypulse\config.toml`.
  - `fr_8_ac2_missing_file_gives_defaults` – no file -> defaults, `log` not called, no file created.
  - `fr_8_ac3_save_load_round_trip` – save into a not-yet-existing folder, load equals; no `config.toml.tmp` left.
  - `fr_8_ac3_save_replaces_existing` – two saves with different values, load returns the second.
  - `fr_8_ac3_partial_file_on_disk_gets_defaults` – hand-written partial file.
  - `fr_8_ac2_corrupt_file_renamed_to_bad` – garbage bytes (also invalid UTF-8) -> defaults, `config.toml` gone, `config.toml.bad` holds the original bytes, `log` called once; a second corrupt load replaces the old `.bad`.
  - `fr_8_ac2_bad_values_clamped_from_file` – `poll_interval_ms = 1` on disk -> 500, file not renamed (clamping is not corruption).
  - `fr_8_ac3_save_to_unwritable_path_is_error` – parent is an existing file (as in `log.rs`) -> `Err`, no panic.
- **Done**: check command green; still not wired.
- **Covers**: FR-8 AC1 (path), AC2 (no file, corrupt -> `.bad`, logged, clamped), AC3 (temp + rename, temp-folder tests).
- **Depends on**: S8-T1.

### S8-T3 – Config drives the timer list and the poll interval; loaded at start
- **Files**: `src/app.rs`, `src/main.rs`, `src/config.rs` (remove the dead-code allow), `docs/decisions.md`.
- **What**:
  - Remove `POLL_INTERVAL_MS` and `TIMER_MINUTES`. `State::new(config: Config)` stores it. `menu_items(visible, minutes: &[u32])`; `MenuCommand::from_id` bounds countdowns by `config::MAX_TIMERS`; `timer_command` takes the minutes from `self.config.timer_minutes`.
  - `main::run`: `let path = config::default_path();` -> `config::load(p, |l, m| log::log(l, m))` or defaults + one INFO line when `APPDATA` is unset; `SetTimer(.., state.config.poll_interval_ms, ..)`; `ShowMenu` passes the list.
  - decisions.md: release exe size before/after and Private Bytes one minute after start (see "New dependencies"); mark the `POLL_INTERVAL_MS` and `TIMER_MINUTES` lines as done by FR-8.
- **Tests (unit)**:
  - `fr_3_ac2_poll_interval_is_one_second` becomes "default config gives 1000 ms" (same intent, not weakened).
  - `fr_5_ac4_menu_items_order` uses `Config::default().timer_minutes` – same expected items.
  - `fr_8_ac1_custom_timer_list_in_menu` – `[3, 90]` -> two items «Таймер 3 мин», «Таймер 90 мин» with ids 100, 101.
  - `fr_8_ac1_countdown_uses_config_minutes` (`gdi_lock`) – state with `[3, 90]`: `Countdown(1)` -> 90 min countdown running; `Countdown(5)` (inside `MAX_TIMERS`, past the list) does nothing.
  - `fr_5_ac4_menu_commands_round_trip` – ids up to `MAX_TIMERS - 1` round-trip; `COUNTDOWN_BASE + MAX_TIMERS` -> `None`.
- **Done**: check command green; with no config file the program behaves exactly as before; a hand-written `timer_minutes = [1, 2]` shows two timer items after restart.
- **Covers**: FR-8 AC1 (timer durations used), FR-5 AC4 (list from config), AC2 (interval from config, clamped).
- **Depends on**: S8-T2.

### S8-T4 – Visible icons from config, saved after every menu change
- **Files**: `src/app.rs`, `src/main.rs`, `src/config.rs` (if a helper fits there).
- **What**:
  - `State::new` applies `config.icons` to the CPU/RAM slots (timer always visible, GPU/mouse unchanged, so at least the timer icon is always shown and the "last visible icon" rule holds at start).
  - `State::toggle` updates `self.config.icons` together with `Slot.visible` (one place); when `tray::add` fails and `main` sets the slot hidden again, the config is set back too (helper `State::set_visible(metric, bool)` used by both).
  - `wnd_proc`: after `Some(true)` / `Some(false)` from `toggle` (and the final add result), `config::save(path, &s.config)`; error -> ERROR log, no dialog. `None` (refused) -> no save.
- **Tests (unit, `gdi_lock`)**:
  - `fr_8_ac1_state_applies_visible_icons` – config with `cpu = false` -> CPU slot hidden, RAM and timer visible; `restyle_to` another colour -> `apply` only for visible ids.
  - `fr_8_ac3_toggle_updates_config` – toggle RAM -> `state.config.icons.ram == false`; toggle back -> true.
  - `fr_8_ac3_refused_toggle_keeps_config` – the last-visible rule still refuses (existing `fr_4_toggle_visibility` unchanged and green); config unchanged.
  - `fr_8_ac3_toggle_then_save_round_trip` – temp folder: toggle CPU, `save`, `load` -> `cpu = false` (the end-to-end of what `wnd_proc` does, without a window).
- **Done**: check command green; hiding CPU from the menu writes `%APPDATA%\traypulse\config.toml` with `cpu = false`, and after restart CPU stays hidden.
- **Covers**: FR-8 AC1 (visible icons), AC3 (saved after every menu change), FR-4 (checkboxes saved).
- **Depends on**: S8-T3.

### S8-T5 – GPU and mouse intervals in config (Q2 = yes)
- **Files**: `src/config.rs`, `src/sources/gpu.rs`, `src/sources/mouse.rs`, `src/main.rs`, `src/app.rs` (test helper), `docs/decisions.md`.
- **What**: `gpu_interval_s` (2; 1 ..= 60) and `mouse_interval_s` (60; 10 ..= 600) are already in the struct from S8-T1. `GPU_INTERVAL` and `MOUSE_INTERVAL` constants are removed; `Gpu::new` takes the configured duration (`GPU_RETRY` stays a constant); `MouseThread::spawn(interval, post)` passes it to `run`; the INFO line «searching every 60 s» uses the configured value. GPU reads still happen on the poll tick, so the effective GPU interval is never shorter than `poll_interval_ms` (documented in decisions.md, no extra code).
- **Tests (unit)**: existing GPU/mouse tests use `Config::default()` values instead of the removed constants, assertions unchanged (`fr_7_ac3_request_at_start_and_on_timeout` still checks every wait got the interval); a test that a config with `mouse_interval_s = 120` reaches the thread's wait.
- **Done**: check command green; defaults behave exactly as before.
- **Covers**: §5 "polling tunables", FR-8 AC2 (clamping tested in S8-T1); CLAUDE.md "tunables are configuration".
- **Depends on**: S8-T3.

### S8-T7 – Autostart: `RunKey` trait, `HkcuRun` over `windows-registry`, pure helpers
- **Files**: `Cargo.toml` (`windows-registry`), `Cargo.lock`, `src/config.rs` (spec layout: "config.rs – TOML, defaults, autostart"; a separate `autostart.rs` only if `config.rs` passes ~400 lines).
- **What**:
  - `RUN_KEY = r"Software\Microsoft\Windows\CurrentVersion\Run"`, `RUN_VALUE = "traypulse"`.
  - `trait RunKey` (Design notes); `HkcuRun`: `get` = `CURRENT_USER.open(RUN_KEY)?.get_string(RUN_VALUE)` with "file not found" (key or value) -> `Ok(None)`; `set` = `CURRENT_USER.create(RUN_KEY)?.set_string(RUN_VALUE, v)`; `remove` = `remove_value`, "not found" -> `Ok(())`. No `unsafe` here (the crate wraps it).
  - `run_value(exe) -> String`, `points_to(value, exe) -> bool` (Q4), `is_enabled(&dyn RunKey, exe) -> Result<bool, Error>`, `set_enabled(&dyn RunKey, exe, on) -> Result<(), Error>` (on = write `run_value`, overwriting a stale path; off = remove).
- **Tests (unit, fake `RunKey` only; the real HKCU key is never opened in tests)**:
  - `fr_8_ac4_run_value_is_quoted` – `C:\Program Files\tp\traypulse.exe` -> `"C:\Program Files\tp\traypulse.exe"` with the quotes.
  - `fr_8_ac4_points_to` – quoted same path true; different case true (Q4); unquoted same path true; other exe false; empty false.
  - `fr_8_ac4_enable_disable_round_trip` – fake empty -> `is_enabled` false -> `set_enabled(true)` -> value is `run_value`, `is_enabled` true -> `set_enabled(false)` -> `None`.
  - `fr_8_ac4_stale_path_shows_disabled_and_is_overwritten` – fake holds another exe path -> `is_enabled` false -> enable writes the current path.
  - `fr_8_ac4_registry_error_is_err_not_panic` – failing fake -> `Err` from both functions.
- **Done**: check command green; `cargo tree -d` shows no duplicate `windows-*` crates; module code unused outside tests until S8-T8.
- **Covers**: FR-8 AC4 (value, quoting, `windows-registry`, registry behind a trait).
- **Depends on**: Q0, Q4 (resolved). Branch `feat/fr-8-autostart` after `feat/fr-8-settings` is merged.

### S8-T8 – «Автозапуск» menu item with the real registry state; manual checks of FR-8
- **Files**: `src/app.rs`, `src/main.rs`, `src/text.rs`, `docs/decisions.md`.
- **What**:
  - `MenuCommand::ToggleAutostart` (new id, e.g. 6; existing ids unchanged); `text::MENU_AUTOSTART = «Автозапуск»` (Q5); `menu_items(.., autostart: bool)` places it after the icon checkboxes, before the separator and «Выход».
  - `ShowMenu`: `config::is_enabled(&HkcuRun, &current_exe)` read now; error or `current_exe` failure -> unchecked + ERROR log.
  - `Command(ToggleAutostart)`: read the real state again (not the menu snapshot), `set_enabled(!state)`; error -> ERROR log, no dialog. Nothing goes into `config.toml`.
- **Tests (unit)**:
  - `fr_5_ac4_menu_items_order` – expected list gains «Автозапуск» checked/unchecked at its place; everything else unchanged.
  - `fr_8_ac4_autostart_command_round_trip` – id round-trips through `from_id` and `classify`; ids still unique and non-zero.
  - `fr_8_ac4_toggle_reads_registry_not_snapshot` – pure helper `autostart_toggle(&dyn RunKey, exe)` on a fake that changed after the menu opened: flips the current value.
- **Done**: check command green; user confirmed every "check by hand" item below; numbers recorded in `docs/decisions.md`.
- **Covers**: FR-8 AC4 (checkbox shows registry), AC5 (manual), NFR-1/NFR-2 at this stage.
- **Depends on**: S8-T7 (and S8-T4).

## Check by hand (the stage is not closed without the user's confirmation)

Final list for FR-8 AC5 (S8-T8). Use the release exe unless stated.

- [ ] No `%APPDATA%\traypulse\config.toml`: the program starts with all defaults and creates no file; hiding «RAM» creates the file with `ram = false`.
- [ ] Icon choice survives a reboot (sign out/in or restart) (AC5).
- [ ] Hand-edited `timer_minutes = [1, 2]` and `poll_interval_ms = 100`: after restart the menu shows two timers, CPU updates about twice a second (clamped to 500 ms), no crash.
- [ ] Hand-corrupted `config.toml` (e.g. `[[[`): program starts with defaults, file renamed to `config.toml.bad`, one ERROR line in the log, no crash, no dialog (AC5).
- [ ] «Автозапуск» checked writes `traypulse` = `"<path>\traypulse.exe"` in `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` (check in `regedit`); after sign-in the program starts (AC5); unchecking removes the value.
- [ ] Autostart enabled from a debug run (`cargo run`) writes the `target\debug\traypulse.exe` path; uncheck it afterwards.
- [ ] Value deleted in `regedit` while the program runs: the next menu open shows the box unchecked (real registry state, AC4). Value pointing to another exe: shown unchecked (Q4).
- [ ] Task Manager > Startup apps lists `traypulse`; disabling it there does not crash the program and does not change the `Run` value, so the checkbox stays checked. Known limitation (see risks), not a defect.

## One-hour numbers to collect (deferred until after stage 9, per the user)

- Release exe size and Private Bytes before and after stage 8 (end of S8-T8: exe 541 184 bytes, Private Bytes 1 900 544 after 60 s, 154 handles, scratch APPDATA, menu not opened).
- After one hour: Private Bytes <= 10 MB, idle CPU < 0.5 %, handle and GDI counts flat (NFR-1, NFR-2).

## Acceptance coverage

| AC | Automated | Manual |
| --- | --- | --- |
| FR-8 AC1 | S8-T1 (struct, defaults), S8-T2 (`path_in`), S8-T3 (timer list), S8-T4 (visible icons) | S8-T8 |
| FR-8 AC2 | S8-T1 (clamping, wrong type), S8-T2 (no file, corrupt -> `.bad`, logged, clamped from file) | S8-T8 (hand-corrupted file) |
| FR-8 AC3 | S8-T1 (text round trip, partial), S8-T2 (save/load in temp folder, atomic replace), S8-T4 (saved after toggle) | S8-T8 |
| FR-8 AC4 | S8-T7 (value, quoting, fake `RunKey`), S8-T8 (menu item, reads registry) | S8-T8 (regedit, sign-in) |
| FR-8 AC5 | – | S8-T8 |

## Open questions and risks

Resolved by the user on 2026-11-26:
- Q0 – RESOLVED: `serde`, `toml`, `windows-registry` approved with the feature/version plan above; measure exe size and Private Bytes before/after in S8-T3/S8-T8; stop and ask if Private Bytes rise by 0.5 MB or more.
- Q1 – RESOLVED: menu checkboxes only for CPU and RAM; GPU, mouse and timer have none. S8-T6 removed; SPEC §3 now says "toggle CPU and RAM icons".
- Q2 – RESOLVED: config also holds `gpu_interval_s` (2, 1 ..= 60) and `mouse_interval_s` (60, 10 ..= 600); out of range -> clamp plus one WARN log line; colours stay in code; `GPU_RETRY` stays a constant.
- Q3 – reserved, unused (clamp bounds are small decisions in decisions.md).
- Q4 – RESOLVED: «autostart enabled» = the HKCU Run value, unquoted, equals the current exe path case-insensitively.
- Q5 – RESOLVED: menu item text «Автозапуск».

Risks:
- Disabling the program in Task Manager › Startup apps sets a flag under `...\Explorer\StartupApproved\Run`, not the `Run` value; the checkbox then still shows "on" although Windows will not start it. AC4 names only the `Run` value, so this is noted, not handled (manual check item records what happens).
- `std::env::current_exe()` during development points into `target\debug`; enabling autostart from a debug run writes that path. Manual checks use the release exe.
- A path with characters that are not valid UTF-16 pairs would be written lossily by `Path::display`; not expected for real install paths.
- Two copies cannot write the file at once (single-instance mutex), so no file lock is needed. A save failure (disk full, read-only folder) is logged and the in-memory choice is kept for the session.
- A corrupt file is replaced on the next save; the `.bad` copy keeps the user's text for inspection and is overwritten by the next corruption event (one level only).
- Antivirus software may flag programs that write to `Run`; nothing to do in code, README mention belongs to FR-9.
- The `toml` crate's exact version and feature names must be re-checked at `cargo add` time; the feature list above is from the current docs.
