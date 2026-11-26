# Stage 7 – Mouse battery through the 2.4 GHz dongle (FR-7)

Source: `docs/SPEC.md` §1 and §3 (fourth metric icon: Hellyberry HM47 Pro battery through its dongle), FR-7 AC1–AC10 and "Limits", §5 (log), §6 Integrations (Win32 HID, read-only), §7 NFR-1/NFR-2 and performance rules (report 4 pushed by the dongle plus one poll per minute; redraw only on change), §8 Testing (`parse_report4`, `MouseSource` fake), §8 "MVP is done when" (mouse item), §9 Stages (row 7), §10 Default decisions (HID on one background thread, result via `PostMessageW`). Protocol: `docs/mouse-battery.md`; prototype `docs/mouse-battery/battery.py` (git-ignored, read-only reference).

Starting point: five metrics would follow four slots `[Slot; 4]` (`Metric::{Cpu, Ram, Timer, Gpu}`, ids 1–4 = `self as u32 + 1`). Icon colour is one global `Style { size, color }` (`app::current_style` -> `theme::text_color`); `State::update_to`, `render_all`, `restyle_to`, `readd` all draw with `style.color`, so a per-slot colour does not exist yet. `update_to` skips the redraw when the text is unchanged (a colour change at the same percent would be lost). `WM_TRAY = WM_APP + 1` in `tray.rs`; no other `WM_APP` message. `main::run` owns the window and the message loop; `with_state` drops or reposts a message when the state is taken. GPU pattern to reuse: `GpuTemp` trait + fake, `Error::Gpu(&'static str)`, RAII handle with `Drop`, slot hidden in `State::new()` and shown by `set_gpu`, INFO line when the source is disabled, `GetProcessHandleCount` leak test. `Cargo.toml`: only `windows` 0.62.2. No `src/sources/mouse.rs`.

Out of this stage (do not add): a device table / other dongles (stage 12), `RegisterDeviceNotification` (AC7: not in MVP), any write to the device (`HidD_SetFeature`, `HidD_SetOutputReport`, `WriteFile`, SET 06/BD commands), low-battery warnings or thresholds, a «Мышь» menu checkbox (Q3: none), saving intervals or colours to a config file (FR-8), Bluetooth LE (FR-10), `hidapi` or any new crate.

## New dependencies / `windows` features

- No new crate.
- `windows` features to add (spec FR-7): `Win32_Devices_HumanInterfaceDevice`, `Win32_Devices_DeviceAndDriverInstallation`, `Win32_Storage_FileSystem`, `Win32_System_IO`. `Win32_System_Threading` and `Win32_Security` (needed by `CreateFileW`) are already on. Cold build gets a little longer; run `cargo build` once before the first Stop hook.
- Signatures verified in the local `windows-0.62.2` source (`~/.cargo/registry/src/index.crates.io-*/windows-0.62.2/src/Windows/Win32/...`); Context7 was not needed. Re-check if the crate version changes:
  - `Devices::HumanInterfaceDevice`:
    - `HidD_GetHidGuid() -> GUID`
    - `HidD_GetPreparsedData(HANDLE, *mut PHIDP_PREPARSED_DATA) -> bool` (plain `bool`, not `BOOL`)
    - `HidD_FreePreparsedData(PHIDP_PREPARSED_DATA) -> bool`; `PHIDP_PREPARSED_DATA(pub isize)`
    - `HidP_GetCaps(PHIDP_PREPARSED_DATA, *mut HIDP_CAPS) -> NTSTATUS`; success is `HIDP_STATUS_SUCCESS` (`0x0011_0000`), not `STATUS_SUCCESS`
    - `HIDP_CAPS { Usage: u16, UsagePage: u16, InputReportByteLength: u16, OutputReportByteLength: u16, FeatureReportByteLength: u16, .. }`
    - `HidD_GetFeature(HANDLE, *mut c_void, u32) -> bool` (byte 0 of the buffer = report id)
    - (`HidD_GetAttributes(HANDLE, *mut HIDD_ATTRIBUTES) -> bool` exists but is not needed, see S7-T2)
  - `Devices::DeviceAndDriverInstallation`:
    - `CM_Get_Device_Interface_List_SizeW(*mut u32, *const GUID, impl Param<PCWSTR>, CM_GET_DEVICE_INTERFACE_LIST_FLAGS) -> CONFIGRET`
    - `CM_Get_Device_Interface_ListW(*const GUID, impl Param<PCWSTR>, &mut [u16], CM_GET_DEVICE_INTERFACE_LIST_FLAGS) -> CONFIGRET`
    - `CM_GET_DEVICE_INTERFACE_LIST_PRESENT`, `CR_SUCCESS`, `CR_BUFFER_SMALL` (list can grow between the two calls: retry a few times)
  - `Storage::FileSystem` (`CreateFileW` needs `Win32_Security`, `ReadFile` needs `Win32_System_IO`):
    - `CreateFileW(impl Param<PCWSTR>, u32, FILE_SHARE_MODE, Option<*const SECURITY_ATTRIBUTES>, FILE_CREATION_DISPOSITION, FILE_FLAGS_AND_ATTRIBUTES, Option<HANDLE>) -> Result<HANDLE>`
    - `ReadFile(HANDLE, Option<&mut [u8]>, Option<*mut u32>, Option<*mut OVERLAPPED>) -> Result<()>`; a pending overlapped read is `Err` with code `ERROR_IO_PENDING.to_hresult()`
    - `FILE_SHARE_READ`, `FILE_SHARE_WRITE`, `OPEN_EXISTING`, `FILE_FLAG_OVERLAPPED`; `GENERIC_READ` is `Foundation::GENERIC_ACCESS_RIGHTS` (pass `.0`)
  - `System::IO`:
    - `CancelIoEx(HANDLE, Option<*const OVERLAPPED>) -> Result<()>`
    - `GetOverlappedResult(HANDLE, *const OVERLAPPED, *mut u32, bool) -> Result<()>`
  - `System::Threading`:
    - `CreateEventW(Option<*const SECURITY_ATTRIBUTES>, bool, bool, impl Param<PCWSTR>) -> Result<HANDLE>`
    - `SetEvent(HANDLE) -> Result<()>`
    - `WaitForMultipleObjects(&[HANDLE], bool, u32) -> WAIT_EVENT` (`WAIT_OBJECT_0`, `WAIT_TIMEOUT` in `Foundation`)
  - `Foundation::HANDLE` is not `Send`: the stop event and `HWND` cross into the thread as `isize` (spec: `HWND` as `isize`).

## Design notes (binding for the coder)

- **Threading** (spec §10, AC5): the HID handles are created, used and closed only on the mouse thread. The main thread owns the stop event (manual-reset) and the `JoinHandle` in `MouseThread`. `MouseThread` is a local in `main::run`, created after the window, dropped after the message loop ends: `Drop` = `SetEvent(stop)` then `join`, then the event handle closes. Not inside `State`: thread-local destructors of the main thread are not guaranteed to run.
- **Cancel order**: the thread sees the stop event, calls `CancelIoEx` on its own Col04 handle, then `GetOverlappedResult(.., bwait = true)` so the read buffer and `OVERLAPPED` are not freed while the kernel still writes to them. Only then handles close. Same sequence on every close path (error, retry, drop) in the `Drop` of the open-device struct. The buffer and `OVERLAPPED` live in that struct (boxed or otherwise not moved while a read is pending).
- **Pacing without `Instant`**: unlike `Gpu::poll` (main-thread ticks, `Instant` passed in), the thread paces itself with the `WaitForMultipleObjects` timeout (AC5). The loop is tested by recording which timeouts the fake's `wait` got. GET 0x05 goes out 60 s after the last completed read, not on a wall-clock grid (Q5).
- **Messages**: `WM_APP_MOUSE = WM_APP + 2` in `app.rs` next to `WM_TRAY` handling; `mouse.rs` does not know the window: it gets a `post: impl FnMut(Update) + Send` closure, built in `main.rs` around `PostMessageW(HWND(hwnd as _), WM_APP_MOUSE, WPARAM(encode(u)), LPARAM(0))`. `Update` is packed into `wparam` by pure `encode`/`decode` in `mouse.rs`. If `with_state` finds the state taken, the message is reposted (like `TaskbarCreated`), because a dock/undock report is sent only once.
- **Colour**: green is a second colour in `Style` (`charge_color`), so a theme switch recolours it too; each `Slot` gets `charging: bool`; the colour of a slot is `if charging { charge_color } else { color }`. A change of `charging` at the same text must redraw.

## Branches (size)

Two MRs, each under ~450 changed lines:
- `feat/fr-7-mouse-source` – S7-T1 … S7-T4: the source and its thread loop, no UI (module under `#[cfg_attr(not(test), allow(dead_code))]`, as in S6-T1).
- `feat/fr-7-mouse-icon` – S7-T5 … S7-T7: green colour, fifth slot, thread wiring. S7-T8 is the manual check on that branch.

## Tasks

### S7-T1 – `mouse.rs`: report 4 parser, `MouseState`, `Update` codec, `MouseSource` trait, `Error::Mouse`
- **Files**: `src/sources/mouse.rs` (new), `src/sources/mod.rs` (`pub mod mouse;`), `src/error.rs`.
- **What**:
  - Constants: `VID = 0x379A`, `PID = 0xA205`, `USAGE_PAGE = 0x000A`, `USAGE = 0x00`, `REPORT_BATTERY = 0x04`, `FEATURE_POLL = 0x05` (AC1, AC3; a device table is stage 12). `MOUSE_INTERVAL: Duration = 60 s` (GET poll and re-search, AC3/AC7; constant until stage 8, record in `docs/decisions.md`).
  - `#[derive(Clone, Copy, Debug, PartialEq, Eq)] pub struct MouseState { pub connected: bool, pub percent: u8, pub charging: bool }`.
  - `pub fn parse_report4(r: &[u8]) -> Option<MouseState>` (AC4): `r.len() >= 6`, `r[0] == 0x04`, `r[4] <= 100`; `connected = r[1] != 0`, `percent = r[4]`, `charging = r[5] == 1` (Q2: what other byte-5 values mean is unknown; `== 1` follows the spec).
  - `pub enum Update { Absent, Lost, State(MouseState) }` – `Absent`: no dongle at start (hide icon); `Lost`: dongle gone / read failed («–»); `State`: a parsed report. `pub fn encode(Update) -> usize` / `pub fn decode(usize) -> Option<Update>` for `wparam` (e.g. bits: kind, connected, charging, percent); `decode` rejects unknown kinds and percent > 100.
  - `pub enum Wait { Report(Vec<u8>), Timeout, Stop }` and `pub trait MouseSource { fn open(&mut self) -> Result<(), Error>; fn close(&mut self); fn request(&mut self) -> Result<(), Error>; fn wait(&mut self, timeout: Duration) -> Result<Wait, Error>; }` (AC8). `wait` on a closed source only waits for stop or timeout.
  - `Error::Mouse(&'static str)` with `Display` «mouse error: …» (same shape as `Error::Gpu`).
- **Tests (unit)**:
  - `fr_7_ac4_parse_real_reports` – the three spec vectors: `04 01 02 02 28 00 00 00 01 95` -> connected, 40, not charging; `04 01 02 02 64 01 00 00 01 95` -> 100, charging; `04 00 04 02 28 00 00 00 01 95` -> `connected: false`.
  - `fr_7_ac4_parse_rejects` – foreign report id (`05 …`), 5-byte buffer, empty buffer, percent `0xC8` -> `None`; a full 31-byte buffer (report padded with zeros, as Col04 delivers) parses.
  - `fr_7_update_wparam_round_trip` – `Absent`, `Lost`, `State` for 0/40/100 × charging × connected round-trip; `decode` of garbage (unknown kind, percent 101) is `None`.
  - `fr_7_mouse_error_display` (in `error.rs`).
- **Done**: check command green; binary unchanged in behaviour.
- **Covers**: FR-7 AC4, AC8 (trait), AC1/AC3 constants.
- **Depends on**: – (Q2 answered or default).

### S7-T2 – HID wrapper part 1: features, RAII handles, find and open the two collections
- **Files**: `Cargo.toml` (the four features), `src/sources/mouse.rs`.
- **What**:
  - `OwnedHandle(HANDLE)` with `Drop` -> `CloseHandle` (file handles and events). `Preparsed(PHIDP_PREPARSED_DATA)` with `Drop` -> `HidD_FreePreparsedData`.
  - Pure helpers: `split_multi_sz(&[u16]) -> Vec<Vec<u16>>` (NUL-separated list ending in a double NUL; each entry kept NUL-terminated for `PCWSTR`); `is_dongle(path: &str) -> bool` – case-insensitive `vid_379a&pid_a205` in the interface path (Q6; no device is opened just to read its attributes); `pick(&[Caps]) -> Option<(usize, usize)>` over a small own `Caps { usage_page, usage, input_len, feature_len }`: input collection = usage page/usage match and `input_len > 0`, feature collection = match and `feature_len > 0`, distinct entries, else `None` (AC1).
  - `fn interfaces() -> Result<Vec<Vec<u16>>, Error>`: `HidD_GetHidGuid`, `CM_Get_Device_Interface_List_SizeW` + `CM_Get_Device_Interface_ListW` with `CM_GET_DEVICE_INTERFACE_LIST_PRESENT`, retry on `CR_BUFFER_SMALL` (bounded, e.g. 3 times), any other non-`CR_SUCCESS` is `Error::Mouse`.
  - `fn open_path(path, overlapped: bool) -> Result<OwnedHandle, Error>`: `CreateFileW(path, GENERIC_READ.0 (Q6; fall back to `GENERIC_READ | GENERIC_WRITE` only if S7-T8 shows `HidD_GetFeature` needs it), FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, FILE_FLAG_OVERLAPPED or 0, None)` (AC2).
  - `fn caps(h) -> Result<Caps, Error>`: `HidD_GetPreparsedData` into `Preparsed`, `HidP_GetCaps` == `HIDP_STATUS_SUCCESS`.
  - `pub struct HidDongle { stop: HANDLE (borrowed, raw from `isize`), dev: Option<Open> }`; `Open { input: OwnedHandle (overlapped), feature: OwnedHandle, input_len: usize, feature_len: usize }` – lengths from caps, never hardcoded (AC1). `HidDongle::open_device()` filters by `is_dongle`, reads caps of each match (opening and closing it), `pick`s, opens Col04 overlapped and Col05 plain. No dongle / no pair -> `Error::Mouse("dongle not found")`. Every early return drops what was opened (AC2).
- **Tests (unit)**:
  - `fr_7_ac1_split_multi_sz` – two paths, empty list (`[0]`, `[0, 0]`), missing final NUL does not panic.
  - `fr_7_ac1_is_dongle` – real-looking paths `\\?\HID#VID_379A&PID_A205&MI_01&Col04#…` (upper and lower case) true; other VID/PID and `vid_379a&pid_a2050` style near-misses false.
  - `fr_7_ac1_pick_collections` – Col04 (input 31, feature 0) + Col05 (input 0, feature 32) in either order -> both indices; wrong usage page, only one of the two, empty list -> `None`.
  - `fr_7_ac2_no_handle_leak_after_1000_open_close` – real OS calls: 1000 × (`HidDongle` `open_device` + drop) and 1000 × `CreateEventW` into `OwnedHandle`; `GetProcessHandleCount` before/after within the same +200 slack as `fr_6_*`. Passes with and without the dongle (without it only enumeration and the error path run; on the author's PC the real handles are opened, read-only).
- **Done**: check command green; nothing calls the wrapper outside tests.
- **Covers**: FR-7 AC1, AC2, AC9 leak-test part.
- **Depends on**: S7-T1, Q6.

### S7-T3 – HID wrapper part 2: GET 0x05, overlapped read with stop event, clean cancel; `impl MouseSource for HidDongle`
- **Files**: `src/sources/mouse.rs`.
- **What**:
  - `Open` gains a manual-reset read event (`OwnedHandle`), a read buffer of `input_len` bytes and an `OVERLAPPED` (stable address while pending), plus `pending: bool`.
  - `request`: buffer of `feature_len` bytes, byte 0 = `FEATURE_POLL`, `HidD_GetFeature` on Col05; `false` -> `Error::Windows(from_thread)` (AC3). The answer is not read here: it arrives as report 4 on Col04.
  - `wait(timeout)`: closed -> `WaitForMultipleObjects(&[stop], ..)`; open -> start `ReadFile` if no read is pending (`Ok` or `ERROR_IO_PENDING` both mean "wait for the event"), then `WaitForMultipleObjects(&[read_event, stop], false, ms)`: read -> `GetOverlappedResult(.., false)` -> `Wait::Report(buf[..n].to_vec())`; stop -> `Wait::Stop`; `WAIT_TIMEOUT` -> `Wait::Timeout` (the read stays pending and is reused); anything else / read error -> `Err` (AC5, AC7).
  - `close` and `Drop for Open`: if pending, `CancelIoEx(input, Some(&ov))` then `GetOverlappedResult(.., true)` (errors ignored, `ERROR_OPERATION_ABORTED` expected), then the handles drop (Design notes).
  - `impl MouseSource for HidDongle` (`open` = `open_device`, stores `Open`).
  - No `HidD_SetFeature`, `HidD_SetOutputReport`, `WriteFile` anywhere (AC9).
- **Tests (unit)**:
  - `fr_7_ac9_no_write_apis` – `include_str!("mouse.rs")` (and `main.rs`) contain none of the forbidden names; the names are built with `concat!` in the test so the file does not match itself.
  - `fr_7_ac5_closed_wait_honours_stop_and_timeout` – real `HidDongle` without a device and a real stop event: `wait(10 ms)` -> `Timeout`; after `SetEvent` -> `Stop` at once. Hardware-independent.
  - `fr_7_ac3_closed_request_is_error` – `request` on a closed source is `Err`, no panic.
- **Done**: check command green.
- **Covers**: FR-7 AC3, AC5 (OS part), AC7 (error surfaces as `Err`), AC9.
- **Depends on**: S7-T2.

### S7-T4 – Thread loop `mouse::run` over a `MouseSource` (fake-tested)
- **Files**: `src/sources/mouse.rs`, `docs/decisions.md`.
- **What**: `pub fn run(src: &mut dyn MouseSource, interval: Duration, mut post: impl FnMut(Update), mut log_error: impl FnMut(&Error))`:
  - start: `open()`; error -> `post(Absent)` once (main logs the INFO line once), `log_error` not called, then go to the closed loop below: the thread keeps searching every `interval` (Q4: the dongle is removable). Ok -> `request()` (once at start, AC3).
  - loop on `wait(interval)`: `Report(r)` -> `parse_report4(r)` `Some(s)` -> `post(State(s))`, `None` -> ignored; `Timeout` -> `request()` (AC5, Q5: 60 s after the last report 4); `Stop` -> `close()`, return.
  - any `Err` from `wait` / `request` while open -> `close()`, `post(Lost)`, `log_error` once per failure streak (AC7). Then while closed: `wait(interval)`; `Stop` -> return; `Timeout` -> `open()`; ok -> `request()` and back to the open loop (no `post` until a report arrives); error -> stay closed, nothing posted, not logged again. Same closed loop for "absent at start": no second `Absent`, no `Lost`.
  - Asleep is not special here: `State { connected: false, .. }` is posted as is; the app shows «–» (AC6).
- **Tests (unit, scripted fake: queue of `wait` results, results for `open`/`request`, records calls and the timeouts passed to `wait`)**:
  - `fr_7_ac6_no_dongle_posts_absent` – `open` fails -> posts `Absent` once, no log, the loop then waits `interval` (not returning); after `Stop` it returns.
  - `fr_7_ac7_dongle_appears_after_absent` – `open` fails at start, `Timeout` (reopen fails), `Timeout` (reopen ok), report 40 %, `Stop` -> posts `[Absent, State(40)]`, `Absent` only once, `log_error` never called.
  - `fr_7_ac3_request_at_start_and_on_timeout` – open ok, waits `Timeout, Timeout, Stop` -> `request` 3 times; every `wait` got `interval`; `close` called once.
  - `fr_7_ac4_reports_are_posted` – waits: 40 % report, foreign report, asleep report, `Stop` -> posts `[State(40), State(connected false)]`.
  - `fr_7_ac7_error_shows_dash_and_retries_once_per_interval` – report, then `wait` error, then `Timeout` (reopen fails), `Timeout` (reopen ok), report, `Stop`: posts `[State, Lost, State]`; `open` called exactly once after each `Timeout` while closed, never twice in a row without a `wait(interval)` returning `Timeout` in between; `close` after the error; `log_error` once.
  - `fr_7_ac7_request_error_is_lost` – `request` fails on timeout -> `close`, `Lost`.
  - `fr_7_ac5_stop_while_closed_returns` – after `Lost`, `wait` -> `Stop` returns without another `open`.
- **Done**: check command green; `docs/decisions.md` lines for `MOUSE_INTERVAL` and Q4/Q5 answers.
- **Covers**: FR-7 AC3, AC5 (loop), AC6 (no dongle -> Absent), AC7 (also search after absent at start), AC8, spec test list ("no dongle hides the icon", "read error gives «–» and the search runs at most once per 60 s", "asleep gives «–»" source side).
- **Depends on**: S7-T1 (trait); can be done in parallel with S7-T2/T3.

### S7-T5 – Per-slot charging colour (green on the dock)
- **Files**: `src/theme.rs`, `src/app.rs`.
- **What**:
  - `theme::charge_color(light: Option<u32>) -> u32` – green for the dark panel (RGB `6C CB 5F`) and a darker green for the light panel (RGB `0F 7B 0F`) (Q1); `const`s in `theme.rs` until stage 8. A pure `rgb_to_colorref(r, g, b) -> u32` builds the GDI `COLORREF` (`0x00BBGGRR`); the constants are written as RGB triples, not as pre-swapped hex.
  - `Style` gains `charge_color: u32` (filled in `current_style`); `Slot` gains `charging: bool` (false for all existing slots).
  - `State::update_colored_to(metric, text, tip, charging, apply)`: redraw when text **or** `charging` changed, using `charge_color` when `charging`; `update_to` delegates with `charging: false` (existing callers unchanged). `render_all` (and so `restyle_to`, `readd`) draws each slot with its own colour.
- **Tests (unit, `gdi_lock`)**:
  - `fr_7_ac6_rgb_to_colorref` (in `theme.rs`) – `(0x6C, 0xCB, 0x5F)` -> `0x005FCB6C`, `(0x0F, 0x7B, 0x0F)` -> `0x000F7B0F`, `(1, 2, 3)` -> `0x00030201`.
  - `fr_7_ac6_charge_color_from_theme` (in `theme.rs`) – dark, light, unknown (= dark) give the Q1 values as `COLORREF`; both differ from `text_color` of the same theme.
  - `fr_7_ac6_charging_change_redraws_same_text` – on the CPU slot (any slot, mouse slot comes in T6): «40» normal -> «40» charging -> «40» normal: 3 redraws incl. the first, `apply` each time; the pixels of the charging icon carry `charge_color` (via `render::pixels` on the same text, compare RGB of a lit pixel or check the icon handle changed and the slot flag).
  - `fr_7_ac6_restyle_keeps_charging_colour` – a charging slot restyled to another theme is drawn with the new `charge_color`.
  - Existing `fr_2_ac5_*`, `fr_4_ac3_*`, `fr_6_*` unchanged and green (no slot charging by default).
- **Done**: check command green; nothing visible changes (no slot is charging yet).
- **Covers**: FR-7 AC6 (green digits), FR-2 AC7 behaviour preserved.
- **Depends on**: – (Q1). Branch `feat/fr-7-mouse-icon`, after the first MR is merged.

### S7-T6 – Fifth slot: mouse icon, tooltip, `WM_APP_MOUSE` handling in `State`
- **Files**: `src/app.rs`, `src/text.rs`, `src/sources/mouse.rs` (only if a helper is needed).
- **What**:
  - `Metric::Mouse` appended as id 5 (`Metric::ALL` = `[Cpu, Ram, Timer, Gpu, Mouse]`): existing ids 1–4 stay, pinned icons keep their place. `slots: [Slot; 5]`, the mouse slot starts with «–», `text::mouse_tip(None)`, **not visible**.
  - `text::mouse_tip(Option<MouseState>) -> String`: «Мышь: 40%», «Мышь: 100%, заряжается», asleep «Мышь: спит», `None` (lost) «Мышь: –» (Q2). Texts live in `text.rs`.
  - `pub const WM_APP_MOUSE: u32 = WM_APP + 2;` `classify`: `WM_APP_MOUSE` -> `mouse::decode(wparam)` -> `Event::Mouse(Update)`; undecodable -> `None`.
  - `State::mouse_to(u: Update, apply) -> bool` (true = the icon must be added now): `Absent` -> nothing (slot stays hidden), returns false; `Lost` -> text «–», normal colour, tip «Мышь: –»; if the slot is still hidden it becomes visible too (the dongle was opened, so it exists) and the function returns true; `State(s)` with `connected` -> percent, `charging` colour if `s.charging`, tip per above; not connected -> «–», normal colour, «Мышь: спит» (never «0», AC6). Values go through `update_colored_to`; if the slot was hidden it becomes visible and the function returns true (the caller does `tray::add`, no `apply` for the hidden slot).
  - `menu_items` takes `[bool; 5]` and still lists only CPU and RAM (Q3 default). `toggle`'s last-visible rule counts the mouse slot like any other.
  - Existing tests adapted, not weakened: `fr_5_ac4_menu_items_order` gets a 5-element array, same items; `fr_1_2_metric_ids_are_distinct` covers five ids and still checks `Timer == 3`, plus `Gpu == 4`; `fr_2_ac5_restyle_only_when_style_differs` and `fr_6_ac1_init_error_hides_icon` still expect 3 `apply` calls (mouse hidden).
- **Tests (unit)**:
  - `fr_7_mouse_tip_format` (in `text.rs`) – the four exact strings; `mouse_tip` of 100 % charging ≤ 127 UTF-16 units.
  - `fr_7_ac6_absent_keeps_icon_hidden` (`gdi_lock`) – `mouse_to(Absent)` returns false, slot hidden, `restyle_to` another colour: 3 `apply`, none for id 5.
  - `fr_7_ac6_first_state_shows_icon` (also covers "dongle appears after absent at start", Q4) – hidden slot after `Absent`, `mouse_to(State 40)` returns true, no `apply`, slot visible, text «40», tip «Мышь: 40%»; a second `State 40` returns false and calls no `apply`.
  - `fr_7_ac6_dock_turns_green_and_back` – 40 -> 40 charging -> 40: text stays «40», `charging` true then false, 2 redraws after the first show, tip «Мышь: 40%, заряжается» in the middle.
  - `fr_7_ac6_asleep_and_lost_show_dash` – connected 40 -> asleep (charging byte 1) -> «–», not green, «Мышь: спит»; -> `Lost` -> «–», «Мышь: –»; slot stays visible.
  - `fr_7_classify_mouse_message` – `WM_APP_MOUSE` with `encode(State 40)` -> `Event::Mouse(..)`; garbage `wparam` -> `None`; `WM_APP_MOUSE != WM_TRAY`.
- **Done**: check command green; still no thread, so no visible change.
- **Covers**: FR-7 AC6 (display, tooltips, hidden icon), "redraw only on change", stable icon ids.
- **Depends on**: S7-T1, S7-T5.

### S7-T7 – `MouseThread`: spawn, stop event, join; wiring in `main.rs`
- **Files**: `src/sources/mouse.rs`, `src/main.rs`, `src/app.rs` (remove the dead-code allow from `mouse.rs`).
- **What**:
  - `pub struct MouseThread { stop: OwnedHandle, join: Option<JoinHandle<()>> }`; `MouseThread::spawn(post: impl FnMut(Update) + Send + 'static) -> Result<MouseThread, Error>`: creates the manual-reset stop event, passes its raw value as `isize`, the thread builds `HidDongle` and calls `run(&mut dongle, MOUSE_INTERVAL, post, log ERROR)`. `Drop`: `SetEvent(stop)`, `join` (result ignored, `panic = "abort"` in release anyway), then the event closes (AC5).
  - `main::run`: after the GPU block, `let _mouse = MouseThread::spawn(move |u| { PostMessageW(Some(HWND(hwnd_isize as _)), WM_APP_MOUSE, WPARAM(mouse::encode(u)), LPARAM(0)) ... })`; spawn failure is logged as ERROR and the program runs without the mouse source. `_mouse` drops after the message loop (window already destroyed; late posts fail silently).
  - `wnd_proc`: `Event::Mouse(Update::Absent)` -> `log::log("INFO", "mouse source: dongle not found, searching every 60 s")` once (AC6; the thread posts `Absent` only once, Q4); other updates -> `with_state(|s| if s.mouse_to(u, modify) { tray::add(..) /* on failure log and set hidden again */ })`; state taken -> repost the message (Design notes).
- **Tests (unit)**:
  - `fr_7_ac5_thread_stops_and_joins` – `MouseThread::spawn` with a channel-sending `post`, then `drop` within 2 s (measured with `Instant`, generous bound). Passes with the dongle and without it (in both cases the thread waits in `WaitForMultipleObjects` and wakes on the stop event).
  - Absent-then-appears path is covered by `fr_7_ac7_dongle_appears_after_absent` (S7-T4) and `fr_7_ac6_first_state_shows_icon` (S7-T6).
  - `fr_7_ac5_drop_after_stop_is_idempotent` not needed – `Drop` runs once; skipped.
- **Done**: check command green; `cargo run` on the author's PC shows a fifth icon with the battery percent and tooltip «Мышь: N%»; without the dongle no fifth icon and one INFO log line; dongle plugged in later shows the icon within ~60 s.
- **Covers**: FR-7 AC5 (thread, stop, join), AC6 (INFO line, hidden icon), §10 threads decision.
- **Depends on**: S7-T3, S7-T4, S7-T6.
- **Check by hand**: see S7-T8.

### S7-T8 – Manual checks of FR-7 and the one-hour measurement
- **Files**: `docs/decisions.md` (results, numbers), `docs/questions.md` (only if something fails: a question, then a new task).
- **What**: the user runs the list below with the release build; the coder records results.
- **Tests**: none new.
- **Done**: user confirmed every item; numbers recorded.
- **Covers**: FR-7 AC10, NFR-1, NFR-2 at this stage.
- **Depends on**: S7-T7.

## Check by hand (the stage is not closed without the user's confirmation)

- [ ] Percent on the icon equals `python docs/mouse-battery/battery.py` (FR-7 AC10).
- [ ] Mouse on the dock: digits turn green within 4–8 s, tooltip «Мышь: N%, заряжается»; taken off: normal colour within ~5 s. Green is readable on the dark and the light taskbar (Q1).
- [ ] Mouse switched off (or left to sleep): «–», tooltip «Мышь: спит», never «0»; switched on: percent back without restarting the program.
- [ ] Dongle pulled out: «–», no dialog, one ERROR line in the log per failure streak; plugged back in: percent within about a minute.
- [ ] Program started without the dongle: no fifth icon, exactly one INFO line «mouse source: dongle not found …»; dongle plugged in afterwards: icon appears within about a minute.
- [ ] Works while the vendor HM47 PRO program is open (both orders: vendor program first / traypulse first).
- [ ] If `HidD_GetFeature` fails without write access on the author's PC (S7-T8), fall back to `GENERIC_READ | GENERIC_WRITE` (Q6, decided); record it in `docs/decisions.md`. Write functions stay uncalled.
- [ ] «Выход» removes all icons at once and the process ends without delay (thread joined); Explorer restart brings back all five; existing icons keep their pinned places (ids 1–4 unchanged).
- [ ] Theme switch recolours the mouse icon, the green one too.
- [ ] PC sleep and wake with the dongle in: the icon recovers (shows a percent again within a minute).
- [ ] After one hour: Private Bytes ≤ 10 MB, idle CPU < 0.5 %, handle count and GDI objects flat; numbers in `docs/decisions.md` (NFR-1, NFR-2).

## Acceptance coverage

| AC | Automated | Manual |
| --- | --- | --- |
| FR-7 AC1 | S7-T2 (`split_multi_sz`, `is_dongle`, `pick`) | S7-T8 (real dongle found) |
| FR-7 AC2 | S7-T2 (leak test, RAII) | S7-T8 (vendor program open) |
| FR-7 AC3 | S7-T4 (`request` at start and on timeout), S7-T3 (closed request) | S7-T8 |
| FR-7 AC4 | S7-T1 (`parse_report4` on real vectors and rejects) | – |
| FR-7 AC5 | S7-T3 (wait honours stop/timeout), S7-T4 (loop), S7-T7 (stop + join) | S7-T8 («Выход») |
| FR-7 AC6 | S7-T4 (Absent), S7-T5 (green), S7-T6 (display, tips, hidden icon) | S7-T8 |
| FR-7 AC7 | S7-T4 (Lost, retry pacing) | S7-T8 (unplug / replug) |
| FR-7 AC8 | S7-T1 (trait), S7-T4 (fake) | – |
| FR-7 AC9 | S7-T3 (`fr_7_ac9_no_write_apis`), S7-T2 (leak test) | – |
| FR-7 AC10 | – | S7-T8 |

## Open questions and risks

Resolved by the user:

- Q1 (green): RGB `6C CB 5F` on the dark theme, `0F 7B 0F` on the light theme; converted to `COLORREF` (`0x00BBGGRR`) by a pure, unit-tested function (S7-T5).
- Q2 (texts): «Мышь: –» = no dongle / read error; «Мышь: спит» = byte 1 == 0; a sleeping mouse on the dock shows «–» in the normal colour (S7-T6).
- Q3 (menu): no «Мышь» menu checkbox; id 5 appended.
- Q4 (absent at start): icon hidden, one INFO log line (once), the thread keeps searching every 60 s because the dongle is removable, unlike the GPU (S7-T4/T6/T7).
- Q5 (pacing): `WaitForMultipleObjects` timeout; GET 0x05 on wait timeout, 60 s after the last report 4 (S7-T4).
- Q6 (access): `CreateFileW` with `GENERIC_READ`, share `READ | WRITE`; filter by interface path. If `HidD_GetFeature` does not work without write access (found in S7-T8), fall back to `GENERIC_READ | GENERIC_WRITE`; write functions are still never called.

Risks:
- Undocumented protocol: a firmware update may change report 4; `parse_report4` then returns `None` and the icon keeps its last value until `Lost`/`State` – acceptable per spec "Limits" (no crash). Percent is ±10 %, below 20 % unverified.
- `HidD_GetFeature` is synchronous on the Col05 handle; if the dongle hangs mid-request, stop/join waits for it. Not seen in research; the «Выход» check in S7-T8 covers the normal case.
- The overlapped read is the main soundness risk: the buffer and `OVERLAPPED` must outlive a cancelled read (`CancelIoEx` + `GetOverlappedResult(.., true)` before drop). Reviewer must check every close path.
- Two threads write the log file; each line opens/appends/closes, so lines may interleave by order but not corrupt. Acceptable.
- Hardware-dependent tests (`fr_7_ac2_*` leak, `fr_7_ac5_thread_stops_and_joins`) pass with and without the dongle but run different paths; CI runs only the "no dongle" path.
- After PC sleep the handles may go stale; this surfaces as a read error -> «–» -> reopen within 60 s (S7-T8 item).
- Windows may place the fifth icon in the overflow; pinning is manual (Q3, README at FR-9).
