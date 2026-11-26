# TrayPulse – Specification (v1.0, 2026-11-24)

Project and crate name: `traypulse` (repository TrayPulse). Source: the original Russian project plan (see git history of this file). UI texts are Russian and quoted below as such.

## 1. Goal and success criteria

A lightweight Windows 10/11 program written in Rust that shows, as tray icons with drawn digits: CPU load, RAM usage, GPU temperature, battery level of one Bluetooth LE device, plus a timer/stopwatch. One program for all of it, no kernel driver, no administrator rights.

Why tray icons: Windows 11 has no API to embed into the taskbar (no DeskBand), and CPU temperature needs a kernel driver. `Shell_NotifyIconW` is an official API and survives Windows updates. Taskbar overlay and drivers are optional additions after MVP.

Success criteria (checked at every stage, see NFR):

- Private Bytes ≤ 10 MB after one hour of work.
- CPU < 0.5% on average at idle.
- Runs without admin rights and drivers, installs by copying one exe.
- Only official APIs, so Windows updates do not break it.

The MVP is a program the author uses every day. Everything after MVP is added only after it has run for a week without failures.

## 2. Users and roles

One role: the person who runs the program on their own PC. No accounts, no network access, no multi-user behavior. Target audience after release: Windows users who want hardware and peripheral battery info in one place.

## 3. Scope

**MVP (in scope)**

- Four icons: CPU load (%), RAM used (%), GPU temperature (°C), battery of one Bluetooth LE device (%).
- GPU: temperature from D3DKMT adapter perf data (any vendor whose driver reports it; verified on NVIDIA).
- Timer and stopwatch: one separate icon, time chosen from the menu, Windows notification at the end.
- Menu: toggle each icon, autostart, exit.
- Settings in one file under `%APPDATA%`; autostart via the current user's `Run` registry key.
- One exe, no installer, no VC++ Redistributable (static CRT).

**After MVP** (do not implement)

1. Stage 10: AMD GPU, network (`GetIfTable2`), Logitech dongle (HID++ via `hidapi`), then Razer. Each device tested on real hardware.
2. Stage 11: CPU temperature through PawnIO as an optional feature (not bundled, not installed).
3. Stage 12: MSIX package, Microsoft Store and winget, `cargo-deny` before publishing.
4. Stage 13: taskbar overlay, only if users ask.

**Out of scope**: taskbar overlay, CPU temperature and PawnIO, Logitech/Razer dongles, network, graphs, settings window, multiple UI languages, Microsoft Store, AMD GPU.

## 4. Functional requirements

Tests are named after the ID, e.g. `fn fr_5_1_...`. Manual checks cannot be verified from the terminal; list them as "check by hand" and do not close a task without the user's confirmation.

### FR-1 Skeleton (stage 2)

#### FR-1.1 Single instance
A named mutex `Local\traypulse-single-instance`. Acceptance criteria:
- AC1: given one copy is running, when a second copy starts, then it exits silently and adds no icon.

#### FR-1.2 Tray icon survives Explorer restart
Hidden top-level window (not `HWND_MESSAGE`: those do not receive the broadcast `TaskbarCreated`). One icon per metric, own `uID` each, callback `WM_APP + 1`, `NOTIFYICON_VERSION_4`. On `TaskbarCreated` all icons are added again. Acceptance criteria:
- AC1: given the icon is shown, when Explorer is killed (`taskkill /f /im explorer.exe`) and started again, then the icon returns without user action (manual).
- AC2: given the program starts, then a static icon appears (manual).

#### FR-1.3 Exit
Context menu with one item «Выход» (more items added by later stages). `SetForegroundWindow` before `TrackPopupMenu`. Exit deletes every icon with `NIM_DELETE`. Acceptance criteria:
- AC1: given the menu is open, when the user clicks outside, then the menu closes (manual).
- AC2: given the program runs, when «Выход» is chosen, then all icons disappear at once, no ghost icons (manual).
- AC3: Private Bytes < 5 MB at this stage (manual).

Also at this stage: RAII wrappers with `Drop` for `HICON`, `HMENU` and the mutex; `build.rs` with `embed-manifest` (PerMonitorV2, asInvoker); file logger and panic hook from the start; a menu command code parsed into an enum (unit-tested if it appears).

### FR-2 Draw a value into an icon (stage 3)

Acceptance criteria:
- AC1: `format_value(None)` returns «–»; numbers are formatted without units (units live in the tooltip). Tested for 0, 7, 42, 99, 100, `None`.
- AC2: `font_height(chars, size)` is a pure function, tested for 1, 2, 3 characters at 16 and 32 px.
- AC3: given an icon is created and destroyed 10 000 times, then `GetGuiResources(GetCurrentProcess(), GR_GDIOBJECTS)` is the same before and after (test, also in CI on Windows).
- AC4: given `cargo run --example dump_icons`, then PNG files for «7», «42», «100», «–» at 16, 24, 32 px, on a dark and a light background, each with a x8 nearest-neighbour copy, are written to `target/icons/`.
- AC5: icon size comes from `GetSystemMetricsForDpi(SM_CXSMICON, GetDpiForSystem())` and is redrawn on `TaskbarCreated`, `WM_DISPLAYCHANGE`, `WM_SETTINGCHANGE`.
- AC6: text is drawn with GDI, `ANTIALIASED_QUALITY` (not ClearType), alpha per pixel = brightness, then `CreateIconIndirect`; DC, bitmaps and font are released; the old `HICON` is destroyed only after `NIM_MODIFY` with the new one.
- AC7: text colour follows `SystemUsesLightTheme` (0 = dark panel, white text; missing value = white), re-read on `WM_SETTINGCHANGE` with `ImmersiveColorSet`. This value is widely used but undocumented.
- AC8 (manual): «7», «42», «100», «–» are readable at 100%, 150%, 200% in light and dark themes; a theme switch recolours icons without restart; the «100» question is resolved and written to `docs/decisions.md`.

### FR-3 CPU load (stage 4)

- AC1: `usage(prev, cur) -> Option<f32>` = (Δkernel + Δuser − Δidle) / (Δkernel + Δuser), where `GetSystemTimes` kernel time already includes idle. Tested: 0%, 50%, 100%; zero delta returns `None`; first sample returns `None`.
- AC2: sampled every 1 s; the icon and tooltip update only when the string changed.
- AC3 (manual): close to Task Manager. Task Manager now accounts for frequency; if the gap is over 5%, compare with Resource Monitor.

### FR-4 RAM usage (stage 4)

- AC1: percent is `dwMemoryLoad` from `GlobalMemoryStatusEx` (with `dwLength` set), sampled every 1 s.
- AC2: tooltip shows used GB of total GB (`ullTotalPhys`), rounded to tenths; tested. Tooltip is at most 128 characters (`szTip`).
- AC3: given a source stub, the redraw count equals the number of value changes (test in `app.rs`).
- AC4 (manual): equals Task Manager.
- Menu checkboxes «CPU» and «RAM» appear at this stage; saving them is FR-8.

### FR-5 Timer and stopwatch (stage 5)

`timer.rs` is a pure state machine with no OS calls. Modes: stopwatch, countdown. States: stopped, running (start instant + accumulated), paused, finished. Every method (`toggle`, `reset`, `elapsed`, `remaining`) takes `now: Instant`.

- AC1: start, pause, start adds up the time; reset zeroes it (test, no `sleep`).
- AC2: countdown finishes exactly on time; the «finished» event fires once (test).
- AC3: icon text is minutes, seconds during the last minute; countdown rounds up (59.2 s shows «60»). Tooltip is `mm:ss`. Tested formats: 25:00, 1:00, 0:59, 0:01, 0:00.
- AC4: left click (`NIN_SELECT`) starts and pauses. Menu: stopwatch, timer for 5/10/15/25/45/60 minutes (list from config), reset.
- AC5: at the end one notification via `NIM_MODIFY` with `NIF_INFO`, `NIIF_INFO`.
- AC6: a stopped timer icon is not redrawn every second.
- AC7 (manual): a 10-minute timer differs from a phone by less than 1 s; the notification shows (check Do Not Disturb if not); behaviour after sleep is recorded in `docs/decisions.md` (is sleep time counted, does it need a fix).

### FR-6 GPU temperature (stage 6)

- AC1: once at start `D3DKMTEnumAdapters2`, then `D3DKMTQueryAdapterInfo(KMTQAITYPE_ADAPTERPERFDATA)` per adapter; the first adapter with temperature > 0 is kept open, all others are closed at once. No such adapter: source disabled, one INFO log line, icon hidden, no dialogs, no retries.
- AC2: store only the kept adapter handle; every 2 s query `D3DKMT_ADAPTER_PERFDATA.Temperature` (tenths of °C, shown rounded to whole °C); the handle is closed on drop (no leaks).
- AC3: read error or temperature 0 (e.g. during a driver update) closes the adapter, shows «–», and re-initialization (full re-enumeration) happens at most once per minute. Applies only to a source that worked before.
- AC4: access goes through a small trait `GpuTemp` so the logic is tested with a fake: normal read, read error («–»), init error (icon hidden), retry pacing.
- AC5 (manual): matches the driver panel or HWiNFO; no adapter with a temperature (or Windows Sandbox) means no icon and no errors; Private Bytes with the GPU source on still ≤ 10 MB (NVML cost ~19 MB, which is why D3DKMT is used).

### FR-7 Bluetooth LE battery (stage 7)

All WinRT lives in one background `std::thread` with `RoInitialize(RO_INIT_MULTITHREADED)`; blocking `.get()` is allowed only there. Main thread sends commands over `std::sync::mpsc`; results come back with `PostMessageW(hwnd, WM_APP + 2, level, 0)`, the `HWND` is passed as `isize`. The device list goes over a channel plus a notification message.

- AC1: device list from `DeviceInformation::FindAllAsyncAqsFilter(BluetoothLEDevice::GetDeviceSelectorFromPairingState(true))`, only devices with `GattServiceUuids::Battery`.
- AC2: read `BatteryLevel` (0x2A19) with `ReadValueWithCacheModeAsync(Uncached)`, one byte. Parser tested: 0, 57, 100 are valid; 101 and an empty buffer are errors (ignored and logged).
- AC3: subscribe with `WriteClientCharacteristicConfigurationDescriptorAsync(Notify)` and a `ValueChanged` handler; keep the characteristic object alive or notifications may stop.
- AC4: `ConnectionStatusChanged`: disconnect shows «–», reconnect reads and subscribes again; fallback read once a minute. Tested with fake events: icon after connected, disconnected, reconnected.
- AC5: submenu «Устройство» lists devices; an empty list shows «Нет устройств с данными о заряде».
- AC6 (manual): level matches "Settings – Bluetooth & devices"; turning the mouse off gives «–», turning it on restores the value within a minute, no crash; the mouse does not drain noticeably faster (otherwise poll less often); Private Bytes with active WinRT ≤ 10 MB.

### FR-8 Settings and autostart (stage 8)

- AC1: `config.rs` struct with `#[serde(default)]`, path `%APPDATA%\traypulse\config.toml` (from the `APPDATA` environment variable). Holds visible icons, device, timer durations.
- AC2: no file gives defaults; a corrupt file is renamed to `config.toml.bad`, defaults are used, the event is logged; out-of-range values (e.g. interval < 500 ms) are clamped.
- AC3: saved after every menu change through a temp file and `std::fs::rename`. Tests use a temp folder, never the real `APPDATA`: save/load round trip, partial file gets defaults, corrupt file gives defaults, bad values clamped.
- AC4: autostart writes value `traypulse` in `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` = quoted `std::env::current_exe()` path via `windows-registry`. The menu checkbox shows the real registry state, not the config.
- AC5 (manual): icon and device choice survive a reboot; autostart toggles from the menu and the program starts after sign-in; a hand-corrupted `config.toml` does not crash the program.

### FR-9 Release 0.1 (stage 9)

- AC1: exe icon and version resource via `winresource` in `build.rs`.
- AC2: `.github/workflows/release.yml` on tag `v*`, `windows-latest`: `cargo build --release` and `gh release create` with `traypulse.exe`. `contents: write` only in this workflow.
- AC3: README with screenshot, install steps, 0.1 limits (Bluetooth LE only, one GPU vendor), the SmartScreen warning, how to pin tray icons.
- AC4 (manual): the release exe runs in Windows Sandbox; all "MVP is done when" items below are ticked.

## 5. Data model

No database. Two local files and one registry value:

| Item | Location | Content |
| --- | --- | --- |
| Config | `%APPDATA%\traypulse\config.toml` | Visible icons, selected BLE device id, timer durations, polling tunables |
| Log | `%LOCALAPPDATA%\traypulse\traypulse.log` | Errors, source init failures, ignored values, panics |
| Autostart | `HKCU\...\Run\traypulse` | Quoted exe path |

Nothing leaves the machine. No telemetry.

## 6. Integrations

| Data | API | Admin | Stage |
| --- | --- | --- | --- |
| CPU load | `GetSystemTimes` | No | 4 |
| RAM | `GlobalMemoryStatusEx` | No | 4 |
| GPU temperature | D3DKMT (`gdi32.dll`): `D3DKMTEnumAdapters2`, `D3DKMTQueryAdapterInfo` | No | 6 |
| BLE battery | GATT Battery Service, subscription to notifications | No | 7 |
| Timer, stopwatch | internal | No | 5 |
| Theme | registry value `SystemUsesLightTheme` | No | 3 |

Not now: network, Logitech HID++ 2.0, Razer, CPU temperature through PawnIO, ADLX (see "After MVP"). Check a license before reusing foreign code (LGS Tray Battery is GPL-3.0).

## 7. Non-functional requirements

| ID | Requirement | Stage |
| --- | --- | --- |
| NFR-1 | Private Bytes ≤ 10 MB after one hour | all |
| NFR-2 | CPU at idle < 0.5% | all |
| NFR-3 | No admin rights, no drivers, one exe without VC++ Redistributable | all |
| NFR-4 | Digits readable at 100%, 150%, 200% and in both themes | 3 |
| NFR-5 | One week without crashes, no growth of memory or GDI objects | 9 |
| NFR-6 | UI texts are Russian, in a resource file; code, comments, commits, docs are English | all |
| NFR-7 | Only official APIs; DLLs loaded dynamically; no `unwrap()` outside tests (`clippy::unwrap_used = "deny"`) | all |

Performance rules: per-source polling interval (CPU and RAM 1 s, GPU 2 s, battery once a minute or on device notification); an icon is redrawn only if the shown value changed; no async runtime, no WebView, no GUI framework.

Security: no network, no secrets, no elevation (`asInvoker`). DPI awareness PerMonitorV2 via manifest.

## 8. Testing levels

- **Unit (`cargo test`)**: pure functions (`format_value`, `font_height`, `usage`, timer state machine, BLE byte parser, config round trip and clamping) and logic with fakes (`GpuTemp`, BLE events, redraw counting in `app.rs`).
- **Integration (`cargo test`, Windows CI)**: GDI leak test (10 000 icons).
- **Manual**: everything that needs a real taskbar, mouse, GPU or time (icon look, Explorer restart, DPI/theme, real device, notifications, memory over an hour, GDI objects overnight). Collected as "check by hand" lists per stage; agents cannot see the taskbar or a real mouse.
- **No E2E framework.** Rule for sources: OS calls in a thin wrapper, computation in pure functions that need no hardware.

**MVP is done when**

- [ ] Private Bytes ≤ 10 MB after an hour, CPU at idle < 0.5%
- [ ] After `taskkill /f /im explorer.exe` and starting Explorer, icons return by themselves
- [ ] Digits readable at 100%, 150%, 200%, light and dark theme
- [ ] Mouse battery updates and matches "Settings – Bluetooth"; on disconnect the icon shows «–» and does not crash
- [ ] If no adapter reports a temperature, the GPU icon is simply hidden
- [ ] Works on clean Windows 10 and Windows 11 without admin rights
- [ ] A week of use without crashes or memory growth

## 9. Stages

The `/run-stage` loop starts at stage 2. Stage 1 is manual and already done.

| Stage | Requirements | Transition criterion |
| --- | --- | --- |
| 1. Environment and crate | – | Check command passes locally, CI green on the first PR, SPEC committed from `chore/spec`. Done by the user. |
| 2. Skeleton | FR-1 | Check command green, CI green, manual checks of FR-1 passed |
| 3. Draw value into icon | FR-2, NFR-4 | Same, plus GDI leak test and manual checks of FR-2 |
| 4. CPU and RAM | FR-3, FR-4 | Same, plus manual checks of FR-3, FR-4 |
| 5. Timer and stopwatch | FR-5 | Same, plus manual checks of FR-5 |
| 6. GPU temperature | FR-6 | Same, plus manual checks of FR-6 |
| 7. Bluetooth LE battery | FR-7 | Same, plus manual checks of FR-7 |
| 8. Settings and autostart | FR-8 | Same, plus manual checks of FR-8 |
| 9. Release 0.1 | FR-9, NFR-1–5 | All "MVP is done when" items ticked |
| 10–13 | After MVP | Not planned now |

A stage is done when the check command is green, CI is green and the manual checks passed.

Planned code layout (created as needed, not up front):

```text
src/main.rs        entry, single instance, window, message loop
src/app.rs         state: config, last values, tick and menu command handling
src/tray.rs        Shell_NotifyIconW, menu, notifications
src/render.rs      text to HICON (GDI) + pure formatting function
src/config.rs      TOML, defaults, autostart
src/log.rs         file writer, panic hook
src/sources/       cpu.rs, mem.rs, gpu.rs, ble.rs, timer.rs
```

## 10. Assumptions and open questions

Assumptions accepted by the user on 2026-11-24 (also in `docs/decisions.md`):

- UI language is Russian only; texts live in a resource file.
- Verified on an NVIDIA GPU; vendor-specific APIs (NVML/ADLX) are after MVP.
- This SPEC is in English; stages are numbered 1–9 as in the original plan, stage 1 is manual.

Default technical decisions (change only through `docs/questions.md`):

| Topic | Decision | Reason |
| --- | --- | --- |
| Tray and menu | `Shell_NotifyIconW` and `TrackPopupMenu` directly through the `windows` crate, one hidden window | One window gets clicks, `TaskbarCreated`, timer, theme change, background-thread messages; fewer dependencies |
| Threads | Window, icons, CPU/RAM/GPU polling on the main thread; Bluetooth on one background thread, result via `PostMessageW` | WinRT async calls take seconds and events arrive on a pool thread; the main thread must not block |
| Drawing | GDI through `windows`, no extra crates | Already in the system |
| CPU and RAM | `GetSystemTimes`, `GlobalMemoryStatusEx`, no `sysinfo` | Two calls instead of a heavy dependency |
| GPU temperature | D3DKMT via the `windows` crate (`Wdk_Graphics_Direct3D`) | No new dependency, ~0 MB; no adapter with a temperature means the source is off, no errors |
| Config | `serde` + `toml` | Readable file, standard crates |
| Autostart | `windows-registry`, HKCU Run | No admin |
| Timer notification | Tray balloon (`NIF_INFO`) | No extra crate or app registration |
| Logs | Small own logger + panic hook | No console in release, `tracing` is excessive |
| Exe manifest | `embed-manifest` in `build.rs`: PerMonitorV2, asInvoker | Without DPI awareness icons are blurry |
| Errors | One enum per crate, no `anyhow`, no `thiserror` | Profile guidelines |

Open questions:

- Resolved at stage 4 (2026-11-25): «100» stays condensed on the icon, no clamp to «99»; see `docs/decisions.md`.
- Timer behaviour after computer sleep: decided at stage 5 and recorded in `docs/decisions.md`.

Risks: GDI object leaks on redraw (leak test, overnight counter); Windows hides new icons in the tray overflow (show a hint on first start on how to pin them); not every BLE device exposes battery (list only devices with the battery service); unsigned exe triggers SmartScreen (documented in README; Store after MVP); `SystemUsesLightTheme` is undocumented (white text if missing).
