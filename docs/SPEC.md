# TrayPulse – Specification (v1.0, 2026-11-24)

Project and crate name: `traypulse` (repository TrayPulse). Source: the original Russian project plan (see git history of this file). UI texts are Russian and quoted below as such.

## 1. Goal and success criteria

A lightweight Windows 10/11 program written in Rust that shows, as tray icons with drawn digits: CPU load, RAM usage, GPU temperature, battery level of a Hellyberry HM47 Pro mouse (read from its 2.4 GHz dongle), plus a timer/stopwatch. One program for all of it, no kernel driver, no administrator rights.

Why tray icons: Windows 11 has no API to embed into the taskbar (no DeskBand), and CPU temperature needs a kernel driver. `Shell_NotifyIconW` is an official API and survives Windows updates. Taskbar overlay and drivers are optional additions after MVP.

Success criteria (checked at every stage, see NFR):

- Private Bytes ≤ 10 MB after one hour of work.
- CPU < 0.5% on average at idle.
- Runs without admin rights and drivers; installs by copying one exe or, from release 0.2, with a per-user installer.
- Only official APIs, so Windows updates do not break it.

The MVP is a program the author uses every day. Everything after MVP is added only after it has run for a week without failures.

## 2. Users and roles

One role: the person who runs the program on their own PC. No accounts, no network access, no multi-user behavior. Target audience after release: Windows users who want hardware and peripheral battery info in one place.

## 3. Scope

**MVP (in scope)**

- Four icons: CPU load (%), RAM used (%), GPU temperature (°C), battery of the Hellyberry HM47 Pro mouse through its dongle (%).
- GPU: temperature from D3DKMT adapter perf data (any vendor whose driver reports it; verified on NVIDIA).
- Timer and stopwatch: one separate icon, time chosen from the menu, Windows notification at the end.
- Menu (FR-13): «Значки ▸» (CPU, RAM, GPU, Мышь, Таймер), «Вид ▸» (radio «Фигуры» / «Цифры»), «Таймер ▸», autostart, «О программе», exit.
- Settings in one file under `%APPDATA%`; autostart via the current user's `Run` registry key.
- One exe, no VC++ Redistributable (static CRT); the installer of stage 17 only copies that exe.

**After 0.1, approved** (requested by the user, 2026-12-03 and 2026-12-06)

- Stage 14: status colours on the icons (FR-11).
- Stage 15: logo and project cleanup (FR-12).
- Stage 16: structured context menu with icons and «О программе» (FR-13).
- Stage 17: per-user installer built with Inno Setup (FR-14).
- Stage 18: release 0.2 (FR-15).

**After MVP** (do not implement)

1. Stage 10: Bluetooth LE battery (GATT Battery Service through WinRT in a background thread, notification subscription; the former stage 7, kept below as FR-10), AMD GPU, network (`GetIfTable2`), Logitech dongle (HID++ via `hidapi`), then Razer. Each device tested on real hardware.
2. Stage 11: CPU temperature through PawnIO as an optional feature (not bundled, not installed).
3. Stage 12: MSIX package, Microsoft Store and winget, `cargo-deny` before publishing.
4. Stage 13: taskbar overlay, only if users ask.

**Out of scope**: a custom-drawn (owner-drawn or own-window) menu and a dark context menu (no official API for the standard menu, see FR-13), code signing (costs money, SmartScreen stays), MSI, taskbar overlay, CPU temperature and PawnIO, Logitech/Razer dongles, network, graphs, settings window, multiple app UI languages (the app stays Russian; only the installer has Russian, English and Ukrainian, FR-14), Microsoft Store, AMD GPU.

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
- AC2: `font::layout(text, size)` is a pure function over the pixel font (`src/font.rs`): digits `0`–`9`, «–», a narrow «1» for the first character of a three-character string; sets for 16, 20, 24, 28, 32 px, other sizes use the largest `set × k` that fits (k a whole number, ties k = 1), centred. Tested: every value «0»…«199» and «–» fits every size (so «100» and «199» are not clipped), centring is deterministic, sizes below 16 are an error.
- AC3: given an icon is created and destroyed 10 000 times, then `GetGuiResources(GetCurrentProcess(), GR_GDIOBJECTS)` is the same before and after (test, also in CI on Windows).
- AC4: given `cargo run --example dump_icons`, then PNG files for «7», «42», «100», «–» at 16, 24, 32 px, on a dark and a light background, each with a x8 nearest-neighbour copy, plus a font sheet per set (16, 20, 24, 28, 32 px) and a layout table («199» width and margins), are written to `target/icons/`.
- AC5: icon size comes from `GetSystemMetricsForDpi(SM_CXSMICON, GetDpiForSystem())` and is redrawn on `TaskbarCreated`, `WM_DISPLAYCHANGE`, `WM_SETTINGCHANGE`.
- AC6: text is drawn with the pixel font, no anti-aliasing: a lit pixel is the text colour with alpha 255, every other pixel alpha 0 (tested); the 32-bit DIB goes through `CreateIconIndirect`; bitmaps are released; the old `HICON` is destroyed only after `NIM_MODIFY` with the new one. A value that does not fit shows «–» on the icon (the real value stays in the tooltip); debug builds assert, release builds do not panic.
- AC7: text colour follows `SystemUsesLightTheme` (0 = dark panel, white text; missing value = white), re-read on `WM_SETTINGCHANGE` with `ImmersiveColorSet`. This value is widely used but undocumented.
- AC8 (manual): «7», «42», «100», «–» are readable at 100%, 150%, 200% in light and dark themes; a theme switch recolours icons without restart; the «100» question is resolved and written to `docs/decisions.md`.
- AC9: config key `icon_style = "shapes" | "digits"`, default `shapes`; an unknown value gives the default and one WARN log line; the radio items «Фигуры» / «Цифры» in the «Вид» submenu switch the mode and redraws every icon at once, without restart. `digits` is the pixel font of AC2/AC6.
- AC10: `grids::render` (pure, `std` only, no PNG) draws the metric icons from the pixel grids of `assets/icons/TrayPulse grids PRO.txt` (the art source of truth, embedded with `include_str!`, never edited by the code), parsed once in `State::new`; a parse error (unknown section or symbol, wrong row count or length, A/B mismatch, missing grid, duplicate section) fails start-up with `Error::Grid { line, reason }`. Grids exist at 16, 20, 24 and 32 px for CPU, RAM, GPU thermometer, mouse, charging mouse and timer. Grid A holds the outline symbols (`#` alpha 255, `+` 168, `:` 84, `=` 140, `-` 128, `o` inside, `z` bolt, `.` empty), grid B the colours (outline digits `1`–`5`, fill letters `n h d g`, `z`, `.`). CPU, RAM, GPU, mouse and charging mouse are Shaded (A + B, the top filled row is `h`); the timer is Flat at every size (A only, one line colour, one fill colour). Fill is by rows from the bottom, per row in steps of 1/3 with the script thresholds (fraction `< 1/6` skip, `< 1/2` one third, `< 5/6` two thirds, else a full row), computed with whole numbers on `level` 0–100; the timer ring fills clockwise from 12 o'clock with the same quantisation over 4x4 sub-samples per cell. The target size `T` is mapped by `fit(T) -> (s, k, margin)`: the grid size `s` in {16, 20, 24, 32} and whole `k` maximise `s·k <= T`, ties go to the larger grid, the grid is scaled by nearest neighbour and centred (an odd margin puts the extra pixel right/bottom); examples: 17–19 -> 16, 28 -> 24 with margin 2, 40 -> 20 x 2, 48 -> 24 x 2, 64 -> 32 x 2. `T < 16` is an error «Значок меньше 16 пикселей» (`Error::Icon`). No digits or letters on the shapes. Tested: the shipped file parses, each corruption gives `Error::Grid`, the `fit` table for 16–64, placement, fill and ring boundaries, determinism.
- AC11: colours come from the PRO tables of the Dark and Light themes (`theme::GRID_DARK` / `GRID_LIGHT`): each status (green, yellow, red) has its own outline row 1–5 and fill `n h d g`; no data is an empty grey silhouette (grey outline, no fill; the always-filled GPU bulb is gone); the bolt of the charging mouse has its own theme colour and is drawn at any level and status; the timer is blue (`4DA3FF` dark, `1F6FD1` light) and Flat. Status uses the config thresholds: CPU, RAM and GPU the strict rule (`> *_warn` yellow, `> *_crit` red; GPU level is `gpu_scale_min`…`gpu_scale_max`, clamped), the mouse the inclusive one (`<= mouse_warn` yellow, `<= mouse_low` red). A charging mouse is always green and its fill shows the real battery level. The timer level is the remaining share of a countdown and the elapsed share of `stopwatch_ring_min` for the stopwatch (wraps). Optional `[colors.dark]` / `[colors.light]` tables (`ok`, `warn`, `crit`, `timer` as `"#RRGGBB"`; a bad string gives the default) set only the fill `n` of that status; the other eight colours are derived (`h` = n mixed 35 % with white, `d` = n mixed 20 % with black, `g` = n mixed 15 % with white, outline 1–5 = the grey scale mixed 30 % with n); no new keys. Colour mixing rounds half to even. There is no automatic contrast floor: readability (light yellow on the light panel) is judged by hand.
- AC12: the redraw key of a slot is `grids::step` of its grid (filled row thirds for the shaded icons, `level` for the timer ring) plus the tone, the theme, the size and `charging`: for the shaded icons a level change that moves no pixel does not redraw; the timer redraws at most once per percent. `cargo run --example dump_icons` also writes `target/icons/grids-<s>-{dark,light}.png` and an x8 copy `grids-<s>-{dark,light}-x8.png` for s = 16, 20, 24, 32 (rows CPU, RAM, GPU, mouse, charging mouse, timer Shaded, timer Flat; columns no data, 25, 50, 75, 100) and `grids-placed-{dark,light}[-x8].png` (T = 28, 40, 48); the leak test of AC3 passes for both modes.
- AC13 (manual): shapes are crisp at 100 %–300 %, readable in both themes, told apart without labels, the mode switches from the menu without restart.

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

### FR-7 Mouse battery through the 2.4 GHz dongle (stage 7)

Battery of the Hellyberry HM47 Pro mouse in %, read from its 2.4 GHz dongle (VID 0x379A, PID 0xA205). Green digits on the dock, «–» when the mouse sleeps or the dongle is unplugged. Read-only: nothing is ever written to the device. The protocol was found by research: `docs/mouse-battery.md`, local prototype `docs/mouse-battery/battery.py` (not committed, see `.gitignore`).

One background `std::thread` owns the HID handles. Results come back with `PostMessageW(hwnd, WM_APP_MOUSE, ..)`, the `HWND` is passed as `isize`. Win32 HID API of the `windows` crate only, no `hidapi` and no other new crate. Crate features: `Win32_Devices_HumanInterfaceDevice`, `Win32_Devices_DeviceAndDriverInstallation`, `Win32_Storage_FileSystem`, `Win32_System_IO`, `Win32_System_Threading`.

- AC1: find the dongle HID interfaces with `CM_Get_Device_Interface_ListW` and the GUID from `HidD_GetHidGuid`, filter by VID/PID (constants in `mouse.rs`; a device table is stage 12). Among them pick two collections with `HidD_GetPreparsedData` + `HidP_GetCaps` (usage page 0x000A, usage 0x00): one with an input report (Col04) and one with feature reports (Col05). Buffer sizes come from caps (`InputReportByteLength`, `FeatureReportByteLength`), never hardcoded.
- AC2: open both with `CreateFileW` and `FILE_SHARE_READ | FILE_SHARE_WRITE` (the vendor program may hold the dongle); Col04 with `FILE_FLAG_OVERLAPPED`. Handles are RAII wrappers closed on every path.
- AC3: polling: `HidD_GetFeature` on Col05 with byte 0 = 0x05; the dongle answers with input report 4 on Col04. Once at start, then every 60 s (a constant until stage 8). Col04 is also listened to all the time: report 4 arrives by itself on docking and undocking, DPI change, sleep, wake-up and a percent change.
- AC4: pure function `parse_report4(&[u8]) -> Option<MouseState>`, `MouseState { connected, percent, charging }`: byte 0 = 0x04 (otherwise `None`), byte 1 = link (0 = mouse asleep or off), byte 4 = charge in %, byte 5 = charging (1 = on the dock). Percent outside 0–100 or a short buffer gives `None`.
- AC5: thread loop: overlapped `ReadFile` on Col04 and `WaitForMultipleObjects` (read event, stop event) with a 60 s timeout; on timeout send GET 0x05. On exit: set the stop event, `CancelIoEx`, join.
- AC6: display: connected shows the percent; on the dock the same digits in green; asleep shows «–» and the tooltip «Мышь: спит» (never 0%); no dongle at start hides the icon and writes one INFO log line. Tooltip: «Мышь: 40%» / «Мышь: 100%, заряжается».
- AC7: dongle unplugged (`ReadFile` or `HidD_GetFeature` fails): close the handles, the icon shows «–», search for the dongle again every 60 s. `RegisterDeviceNotification` is not needed in the MVP.
- AC8: access through a small trait `MouseSource`, so the logic is tested with fake reports.
- AC9: forbidden in the code: `HidD_SetFeature`, `HidD_SetOutputReport`, `WriteFile` to the dongle. Only GET feature 0x05 and reading input report 4.
- Tests: `parse_report4` on real reports from the research: `04 01 02 02 28 00 00 00 01 95` is 40%, not charging; `04 01 02 02 64 01 00 00 01 95` is 100%, charging; `04 00 04 02 28 00 00 00 01 95` is not connected; a foreign report ID, a short buffer and percent 0xC8 give `None`. Logic with a fake `MouseSource`: no dongle hides the icon; a read error gives «–» and the search runs at most once per 60 s; asleep gives «–». Leak test: after 1000 "open – close" cycles `GetProcessHandleCount` does not grow.
- AC10 (manual): percent matches `python docs/mouse-battery/battery.py`; mouse on the dock gives green digits within 4–8 s, taken off gives normal ones; mouse switched off gives «–» and «спит», switched on brings the percent back without restarting the program; dongle pulled out gives «–» without errors, plugged in brings the percent back within a minute; works while the vendor HM47 PRO program is open; after an hour Private Bytes and CPU are within NFR-1 and NFR-2.
- Limits: accuracy ±10% (this is what the firmware reports); behaviour below 20% is not verified; the protocol is undocumented and a firmware update may break it, then the icon shows «–», it does not crash.

### FR-8 Settings and autostart (stage 8)

- AC1: `config.rs` struct with `#[serde(default)]`, path `%APPDATA%\traypulse\config.toml` (from the `APPDATA` environment variable). Holds visible icons, timer durations.
- AC2: no file gives defaults; a corrupt file is renamed to `config.toml.bad`, defaults are used, the event is logged; out-of-range values (e.g. interval < 500 ms) are clamped.
- AC3: saved after every menu change through a temp file and `std::fs::rename`. Tests use a temp folder, never the real `APPDATA`: save/load round trip, partial file gets defaults, corrupt file gives defaults, bad values clamped.
- AC4: autostart writes value `traypulse` in `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` = quoted `std::env::current_exe()` path via `windows-registry`. The menu checkbox shows the real registry state, not the config.
- AC5 (manual): icon choice survives a reboot; autostart toggles from the menu and the program starts after sign-in; a hand-corrupted `config.toml` does not crash the program.

### FR-9 Release 0.1 (stage 9)

- AC1: exe icon and version resource via `winresource` in `build.rs`.
- AC2: `.github/workflows/release.yml` on tag `v*`, `windows-latest`: `cargo build --release` and `gh release create` with `traypulse.exe`. `contents: write` only in this workflow.
- AC3: README with screenshot, install steps, 0.1 limits (battery of the Hellyberry HM47 Pro mouse through its dongle only, one GPU vendor), the SmartScreen warning, how to pin tray icons.
- AC4 (manual): the release exe runs in Windows Sandbox; all "MVP is done when" items below are ticked.

### FR-10 Bluetooth LE battery (stage 10, after MVP – do not implement now)

Moved here unchanged from the former stage 7.

All WinRT lives in one background `std::thread` with `RoInitialize(RO_INIT_MULTITHREADED)`; blocking `.get()` is allowed only there. Main thread sends commands over `std::sync::mpsc`; results come back with `PostMessageW(hwnd, WM_APP + 2, level, 0)`, the `HWND` is passed as `isize`. The device list goes over a channel plus a notification message.

- AC1: device list from `DeviceInformation::FindAllAsyncAqsFilter(BluetoothLEDevice::GetDeviceSelectorFromPairingState(true))`, only devices with `GattServiceUuids::Battery`.
- AC2: read `BatteryLevel` (0x2A19) with `ReadValueWithCacheModeAsync(Uncached)`, one byte. Parser tested: 0, 57, 100 are valid; 101 and an empty buffer are errors (ignored and logged).
- AC3: subscribe with `WriteClientCharacteristicConfigurationDescriptorAsync(Notify)` and a `ValueChanged` handler; keep the characteristic object alive or notifications may stop.
- AC4: `ConnectionStatusChanged`: disconnect shows «–», reconnect reads and subscribes again; fallback read once a minute. Tested with fake events: icon after connected, disconnected, reconnected.
- AC5: submenu «Устройство» lists devices; an empty list shows «Нет устройств с данными о заряде».
- AC6 (manual): level matches "Settings – Bluetooth & devices"; turning the mouse off gives «–», turning it on restores the value within a minute, no crash; the mouse does not drain noticeably faster (otherwise poll less often); Private Bytes with active WinRT ≤ 10 MB.

### FR-11 Status colours (stage 14, after release 0.1)

Digits keep the theme colour while all is fine and change colour when attention is needed. Since stage 3d digits use the same tone and the same status colours as the shape icons (FR-2 AC11), so both modes show the same status for the same value (user decision 2026-12-06, replaces the separate orange/red constants of the first plan). Not in this stage: the Windows accent colour for the timer (undocumented registry value, contrast risk, no meaning), hysteresis, a settings window.

- AC1: the tone comes from `theme::rising` / `theme::falling` with the FR-2 AC11 thresholds: CPU, RAM and GPU are `Warn` above `*_warn`, `Crit` above `*_crit` (strictly greater); the mouse is `Warn` at or below `mouse_warn`, `Crit` at or below `mouse_low` (inclusive). «No value» has no status colour. Tested at, one below and one above every threshold, and for `None`.
- AC2: defaults `cpu_warn` 90, `cpu_crit` 95, `ram_warn` 60, `ram_crit` 85, `gpu_warn` 80, `gpu_crit` 90, `mouse_warn` 40, `mouse_low` 20; all in `config.toml` with `#[serde(default)]`, clamped (percentages 1–100, temperatures 30–120 °C, `crit` not below `warn`), and a clamped value is logged like the other settings.
- AC3: the `Warn` and `Crit` digit colours are the status fills `n` of the theme's grid table (`GRID_DARK` / `GRID_LIGHT`: yellow and red), including the `[colors.dark]` / `[colors.light]` overrides of `warn` / `crit`. `Ok`, «no value» and the timer keep the theme colour. There is no automatic contrast test; readability is judged by hand, as for the grids.
- AC4: charging wins: a charging mouse is green at any level. Priority `Charging` > `Crit` > `Warn` > theme colour.
- AC5: a digit icon is redrawn only when its text or its digit colour changes (counted in a test with a fake `apply`); a theme change recolours every tone; a failed redraw keeps the old icon as today.
- AC6 (manual): in digits mode push CPU, RAM, GPU past their thresholds (or lower them in `config.toml`) and let the mouse drop to `mouse_warn` / `mouse_low`: digits turn yellow / red and return to the theme colour when the value drops; the colours are readable on the light and the dark panel and after a theme switch; docking a low mouse turns it green; switching «Фигуры» keeps the same status in both modes.

### FR-12 Logo and cleanup (stage 15, after release 0.1)

The placeholder «TP» icon is replaced by a real logo in the pixel style of the tray icons, so the exe, installer, notifications, README and the GitHub page look like one product.

- AC1: one or more logo candidates, or variants of a concept supplied by the user, are drawn as pixel grids (same format idea as `assets/icons/TrayPulse grids PRO.txt`) and rendered as preview sheets at 16, 20, 24, 32, 48, 64 and 256 px on the dark and the light panel; the user picks one. Nothing else in this stage starts before the choice.
- AC2: `assets/app.ico` is regenerated from the chosen logo with the sizes 16, 20, 24, 32, 48, 64, 256 (256 as PNG inside the ICO), 32-bit with alpha; a reproducible generator (example or tool) is committed; `tests/fr_9_ico.rs` checks every size is present.
- AC3: the same logo as PNG for the README header and the GitHub social preview (1280×640) lives in `assets/brand/`; README gets the logo and an illustration of the tray icons (`docs/banner.jpg`); a real screenshot is optional; the broken image TODO is gone.
- AC4: cleanup: no tracked file is unused (checked by grep for each asset and tool), stale docs are removed or updated, `.gitignore` covers local research files and Python caches; the result is listed in the MR.
- AC5 (manual): the new icon looks right in Explorer (all view sizes), and the notification, on both themes (the «Параметры – Приложения» entry is checked in FR-14 AC6).

### FR-13 Context menu (stage 16, after release 0.1)

The standard Win32 popup menu stays (`TrackPopupMenu`); no owner-draw, no own window. It follows the Windows menu guidelines: grouped submenus, radio items for mutually exclusive choices, sentence case, an ellipsis for an item that opens a window.

- AC1: structure (texts in `text.rs`): «Значки ▸» CPU, RAM, GPU, Мышь, Таймер (check items); «Вид ▸» «Фигуры», «Цифры» (radio items, `MFT_RADIOCHECK`, replace the «Фигуры» checkbox); «Таймер ▸» the countdown items, «Секундомер», «Сброс»; separator; «Автозапуск» (check); «О программе»; «Выход». Tested: the built menu has this structure, ids and check/radio states.
- AC2: config `[icons]` gets `gpu`, `mouse`, `timer` (default `true`, `#[serde(default)]`); a hidden GPU or mouse icon is not shown even when data arrives; the last visible icon cannot be hidden (as today). Tested with fakes.
- AC3: menu icons: «Значки» (CPU grid), «Таймер» (timer grid), «О программе» (logo) and each «Значки» item (its own grid) have a 16 px (scaled for DPI: the size from `GetSystemMetricsForDpi(SM_CXSMICON)`) 32-bit premultiplied-alpha bitmap drawn from the pixel grids or the logo, set with `MENUITEMINFOW.hbmpItem`; bitmaps are created once per DPI/theme and freed on exit or change (GDI leak test). A failed bitmap leaves the item without an icon, never without the item.
- AC4: «О программе» shows a standard message box (`MessageBoxW`, owner = the hidden window) with the name, the version from `CARGO_PKG_VERSION` and the repository URL as text; no network, no browser launch.
- AC5 (manual): menu at 100/150/200 %, light and dark panel: icons crisp and readable, radio dot on the active mode, keyboard navigation works, every item does what it says.

### FR-14 Installer (stage 17, after release 0.1)

Inno Setup script `installer/traypulse.iss`, built in CI. Per-user install, no admin rights.

- AC1: `PrivilegesRequired=lowest`, default install dir `{localappdata}\Programs\TrayPulse`, Start menu shortcut, uninstall entry in «Параметры – Приложения» with the logo and version; optional «Запускать TrayPulse автоматически при входе в Windows» task writes the same `HKCU\...\Run\traypulse` value as the menu; the folder page is shown on the first install only (`DisableDirPage=auto`; an upgrade installs into the previously chosen folder); installer UI in Russian, English and Ukrainian (`Russian.isl`, `Default.isl`, `Ukrainian.isl`), picked from the Windows UI language, the language dialog only when none matches (`ShowLanguageDialog=auto`).
- AC2: style: modern wizard with the logo images (`WizardImageFile`, `WizardSmallImageFile`, from `assets/brand/`) and the product colours; texts short, in each of the three installer languages.
- AC3: uninstall stops a running TrayPulse first (closes it via its window message or asks the user), removes the exe, the shortcut and the `Run` value; `%APPDATA%\traypulse` (config) and the log stay unless the user confirms «Удалить настройки?» (Yes/No box after uninstall, default «Нет»).
- AC4: an upgrade over an older version keeps the config and closes the running app before copying.
- AC5: `release.yml` builds the installer after `cargo build --release` and attaches `TrayPulse-Setup-<version>.exe` next to the portable `traypulse.exe`; the version comes from `Cargo.toml`.
- AC6 (manual): install, run, upgrade, uninstall on Windows 11 without admin rights (Windows Sandbox); the logo shows in the «Параметры – Приложения» entry; the SmartScreen warning is expected and described in README.

### FR-15 Release 0.2 (stage 18)

- AC1: version 0.2.0 in `Cargo.toml`, CHANGELOG entry, README updated (logo, banner/screenshot, installer, new menu, status colours).
- AC2 (manual): all manual checks of stages 15–17 ticked; the release exe and installer from CI run in Windows Sandbox; then the user merges `develop` into `main` and tags `v0.2.0`.

## 5. Data model

No database. Two local files and one registry value:

| Item | Location | Content |
| --- | --- | --- |
| Config | `%APPDATA%\traypulse\config.toml` | Visible icons (`[icons]` cpu, ram; gpu, mouse, timer from stage 16), timer durations, polling tunables, status-colour thresholds, shape icons (`icon_style`, `ram_warn`/`ram_crit`, `mouse_warn`, `gpu_scale_min`/`gpu_scale_max`, `stopwatch_ring_min`, `[colors.dark]`/`[colors.light]`) |
| Log | `%LOCALAPPDATA%\traypulse\traypulse.log` | Errors, source init failures, ignored values, panics |
| Autostart | `HKCU\...\Run\traypulse` | Quoted exe path |

Nothing leaves the machine. No telemetry.

## 6. Integrations

| Data | API | Admin | Stage |
| --- | --- | --- | --- |
| CPU load | `GetSystemTimes` | No | 4 |
| RAM | `GlobalMemoryStatusEx` | No | 4 |
| GPU temperature | D3DKMT (`gdi32.dll`): `D3DKMTEnumAdapters2`, `D3DKMTQueryAdapterInfo` | No | 6 |
| Mouse battery | Win32 HID (`windows` crate): `CM_Get_Device_Interface_ListW`, `HidD_GetFeature`, overlapped `ReadFile`; read-only | No | 7 |
| BLE battery | GATT Battery Service, subscription to notifications | No | 10 |
| Timer, stopwatch | internal | No | 5 |
| Theme | registry value `SystemUsesLightTheme` | No | 3 |

Not now: Bluetooth LE battery (stage 10), network, Logitech HID++ 2.0, Razer, CPU temperature through PawnIO, ADLX (see "After MVP"). Check a license before reusing foreign code (LGS Tray Battery is GPL-3.0).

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

Performance rules: per-source polling interval (CPU and RAM 1 s, GPU 2 s, mouse battery: report 4 pushed by the dongle plus a poll once a minute); an icon is redrawn only if the shown value changed; no async runtime, no WebView, no GUI framework.

Security: no network, no secrets, no elevation (`asInvoker`). DPI awareness PerMonitorV2 via manifest.

## 8. Testing levels

- **Unit (`cargo test`)**: pure functions (`format_value`, `font::layout`, `usage`, timer state machine, `parse_report4`, config round trip and clamping) and logic with fakes (`GpuTemp`, `MouseSource`, redraw counting in `app.rs`).
- **Integration (`cargo test`, Windows CI)**: GDI leak test (10 000 icons).
- **Manual**: everything that needs a real taskbar, mouse, GPU or time (icon look, Explorer restart, DPI/theme, real device, notifications, memory over an hour, GDI objects overnight). Collected as "check by hand" lists per stage; agents cannot see the taskbar or a real mouse.
- **No E2E framework.** Rule for sources: OS calls in a thin wrapper, computation in pure functions that need no hardware.

**MVP is done when**

- [x] Private Bytes ≤ 10 MB after an hour, CPU at idle < 0.5%
- [x] After `taskkill /f /im explorer.exe` and starting Explorer, icons return by themselves
- [x] Digits readable at 100%, 150%, 200%, light and dark theme
- [x] Mouse battery updates and matches `battery.py`; on the dock the digits are green; when the mouse sleeps or the dongle is unplugged the icon shows «–» and does not crash
- [x] If no adapter reports a temperature, the GPU icon is simply hidden
- [x] Works on clean Windows 11 without admin rights (Windows 10 not verified, see `docs/decisions.md`)
- [x] A week of use without crashes or memory growth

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
| 7. Mouse battery through the dongle | FR-7 | Same, plus manual checks of FR-7 |
| 8. Settings and autostart | FR-8 | Same, plus manual checks of FR-8 |
| 9. Release 0.1 | FR-9, NFR-1–5 | All "MVP is done when" items ticked |
| 3c. Shape icons | FR-2 AC9–AC13 | Same, plus manual checks of FR-2 AC13 (after release 0.1, before stage 14) |
| 3d. Pixel grids | FR-2 AC9–AC13 | Same, plus the manual checks of `docs/tasks/s3d-icon-grids.md` (replaces the vector and picture drawing of 3c) |
| 14. Status colours | FR-11 | Same, plus manual checks of FR-11 (after release 0.1) |
| 15. Logo and cleanup | FR-12 | Same, plus manual checks of FR-12 |
| 16. Context menu | FR-13 | Same, plus GDI leak test and manual checks of FR-13 |
| 17. Installer | FR-14 | Same, plus manual checks of FR-14 |
| 18. Release 0.2 | FR-15 | All manual checks of stages 15–17 ticked, `v0.2.0` tagged |
| 10–13 | After MVP (stage 10 includes Bluetooth LE battery, FR-10) | Not planned now |

A stage is done when the check command is green, CI is green and the manual checks passed.

Planned code layout (created as needed, not up front):

```text
src/main.rs        entry, single instance, window, message loop
src/app.rs         state: config, last values, tick and menu command handling
src/tray.rs        Shell_NotifyIconW, menu, notifications
src/render.rs      text to HICON (GDI) + pure formatting function
src/config.rs      TOML, defaults, autostart
src/log.rs         file writer, panic hook
src/sources/       cpu.rs, mem.rs, gpu.rs, mouse.rs, timer.rs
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
| Threads | Window, icons, CPU/RAM/GPU polling on the main thread; the mouse dongle (HID) on one background thread, result via `PostMessageW` | Overlapped HID reads and waits for events must not block the main thread |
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

Risks: GDI object leaks on redraw (leak test, overnight counter); Windows hides new icons in the tray overflow (show a hint on first start on how to pin them); the mouse protocol is undocumented and a firmware update may break it (the icon shows «–», no crash); unsigned exe triggers SmartScreen (documented in README; Store after MVP); `SystemUsesLightTheme` is undocumented (white text if missing).
