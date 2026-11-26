# Stage 6 – GPU temperature (FR-6)

Source: `docs/SPEC.md` §2 (fourth icon, GPU temperature in °C; originally NVIDIA only via NVML, now D3DKMT, see S6-T5), FR-6 AC1–AC5, §6 Integrations (NVML, `nvml.dll` from the driver, crate `nvml-wrapper`, loaded at runtime, no admin), §7 NFR-1 (Private Bytes ≤ 10 MB, "first place where NFR-1 can fail"), NFR-7 (DLLs loaded dynamically) and performance rules (GPU every 2 s, redraw only if the shown value changed), §8 Testing (`GpuTemp` with a fake), §8 "MVP is done when" (no NVIDIA → GPU icon simply hidden), §9 Stages (row 6), §10 Default decisions (GPU NVIDIA: `nvml-wrapper`).
Starting point: three slots `[Slot; 3]` (`Metric::{Cpu, Ram, Timer}`, ids 1, 2, 3 = `self as u32 + 1`); `State::new()` builds every slot visible; `State::tick` (1 s, `POLL_TIMER_ID`) samples CPU and RAM through `note` (logs only the ok→error transition) and `report`/`update_to` (redraw only on a text change, `apply` only on a text or tip change); `State::timer_to(now, apply)` is the testable pattern for a source driven by `Instant`. `Error` has one variant `Windows`. `main::run` adds visible slots, `WM_DESTROY` deletes every `Metric::ALL` id, `menu_items(visible: [bool; 3])`. `Cargo.toml` has only `windows` (with `Win32_System_LibraryLoader`, `Win32_System_SystemInformation`). No `src/sources/gpu.rs`.

Out of this stage (do not add): vendor-specific APIs (NVML/ADLX, after MVP), GPU selection (stage 10), other GPU metrics (load, fan, power), a GPU temperature threshold or colour, a «GPU» menu checkbox unless Q2 says so, saving GPU visibility or intervals to a config file (FR-8), retry when no adapter was found at start (AC1: source disabled), a settings window.

> History: the NVML wording in S6-T1, Q1, Q3 and Risks below is superseded by S6-T5 (D3DKMT) and kept as a record.

## New dependencies / `windows` features

- New crate `nvml-wrapper` (spec §6, §10), latest release on crates.io, `default-features = false` unless a needed item is behind a feature. Needs approval (Q1). It brings `nvml-wrapper-sys`, `libloading`, `bitflags`, `wrapcenum-derive` (proc macro), and `thiserror` as transitive dependencies; the "no `thiserror`" rule is about our crate's own error type and is not affected.
- `windows` features: none new expected. If Q3 (b) is chosen, `GetSystemDirectoryW` is in `Win32::System::SystemInformation` (already enabled) – verify the 0.62 signature on docs.rs / Context7 before coding.
- Verified via Context7 during planning (re-check the exact version at coding time): `Nvml::init() -> Result<Nvml, NvmlError>` loads `nvml.dll` (Windows default), calls `nvmlInit_v2` and loads all symbols; `Nvml::builder().lib_path(&OsStr).init()`; `Nvml::device_by_index(u32) -> Result<Device<'_>, NvmlError>` (borrows `Nvml`, hence AC2 "store only `Nvml`"); `Device::temperature(TemperatureSensor) -> Result<u32, NvmlError>` (°C); `Drop for Nvml` calls `nvmlShutdown` and ignores errors; a missing DLL is `NvmlError::LibloadingError`, no NVIDIA driver is `DriverNotLoaded`.

## Branches (size)

One MR, `feat/fr-6-gpu-temp`, tasks S6-T1 … S6-T4, estimated ~430 changed lines in `src/` and `docs/` (the `Cargo.lock` additions are not counted).

## Tasks

### S6-T1 – `nvml-wrapper`, `Error::Nvml`, `GpuTemp` trait and the NVML wrapper (NVML parts SUPERSEDED by S6-T5; the `GpuTemp` trait stays)
- **Files**: `Cargo.toml`, `Cargo.lock`, `src/error.rs`, `src/sources/gpu.rs` (new), `src/sources/mod.rs` (`pub mod gpu;`).
- **What**:
  - `Error::Nvml(nvml_wrapper::error::NvmlError)` with `Display` («nvml error: …») and `From`.
  - `pub trait GpuTemp { fn read(&mut self) -> Result<u32, Error>; fn reinit(&mut self) -> Result<(), Error>; }` – the only seam between logic and NVML (AC4).
  - `pub struct NvmlTemp(Option<Nvml>)` (AC2: stores only `Nvml`, never a `Device`):
    - `NvmlTemp::open() -> Result<NvmlTemp, Error>` – `Nvml::init()` (or the builder with the System32 path, Q3). Called once at start (AC1).
    - `read`: `device_by_index(0)?.temperature(TemperatureSensor::Gpu)?` on every call; `None` inside → `Err(Error::Nvml(NvmlError::Uninitialized))`, no new variant.
    - `reinit`: set the field to `None` first (drop = `nvmlShutdown`), then `Nvml::init()` again; on failure the field stays `None`.
  - `#[cfg_attr(not(test), allow(dead_code))]` on the module until S6-T3 wires it (same as S4-T1, S5-T1).
- **Tests (unit)**:
  - `fr_6_nvml_error_display` (in `error.rs`) – `Error::from(NvmlError::DriverNotLoaded).to_string()` starts with «nvml error:» and contains the NVML text.
  - `fr_6_ac2_closed_wrapper_reads_error` (in `gpu.rs`) – `NvmlTemp(None).read()` is `Err(Error::Nvml(NvmlError::Uninitialized))` without touching the DLL.
  - No test calls `NvmlTemp::open()`: the result depends on this machine's GPU (testing guideline); the real path is a manual check in S6-T4.
- **Done**: check command green; `cargo build` cold-builds the new crate; the binary still starts with the three existing icons (nothing calls NVML yet).
- **Covers**: FR-6 AC1 (init entry point), AC2, AC4 (trait).
- **Depends on**: – (Q1 and Q3 answered).

### S6-T2 – Polling logic: 2 s reads, «–» on error, re-init at most once per minute (pure, fake source)
- **Files**: `src/sources/gpu.rs`, `docs/decisions.md`.
- **What**:
  - `pub struct Gpu { src: Box<dyn GpuTemp>, interval: Duration, retry: Duration, next_read: Option<Instant>, last_reinit: Option<Instant>, failed: bool }` with `Gpu::new(src, interval, retry)`.
  - `pub fn poll(&mut self, now: Instant, log_error: impl FnMut(&Error)) -> Option<Option<u32>>`:
    - not due yet (`now < next_read`) → `None` (nothing to show, no OS call); the first call is always due;
    - due: `read()`; ok → `Some(Some(t))`, `failed = false`; error → `Some(None)` (the app shows «–», AC3), logged only on the ok→error transition (same rule as `app::note`);
    - after a failed read, `reinit()` if `last_reinit` is `None` or `now - last_reinit >= retry` (AC3 "at most once per minute"; the first attempt is right after the first failure); a failed re-init is not logged again while `failed` stays true;
    - `next_read = now + interval`; `checked_duration_since` / `saturating_*` only, an earlier `Instant` cannot panic.
  - `GPU_INTERVAL: Duration = 2 s` and `GPU_RETRY: Duration = 60 s` as `const` in `gpu.rs` until config at stage 8 (record in `docs/decisions.md`, same as `POLL_INTERVAL_MS`); tests pass their own values through `Gpu::new`.
- **Tests (unit, in `gpu.rs`, a scripted fake `GpuTemp` with a queue of results and counters for `read` / `reinit`, `t0 = Instant::now()` plus offsets, no `sleep`)**:
  - `fr_6_ac2_reads_every_two_seconds` – 1 s ticks from t0 to t0+10 s: `read` called 6 times (0, 2, … 10 s), odd ticks return `None`, even ticks `Some(Some(54))`.
  - `fr_6_ac4_normal_read` – fake returns 54 → `Some(Some(54))`; no `reinit`, no log.
  - `fr_6_ac3_read_error_shows_dash` – fake fails → `Some(None)`; next good read → `Some(Some(t))`; log called once for a streak of three failures, again on a new streak.
  - `fr_6_ac3_reinit_at_most_once_per_minute` – reads fail from t0 to t0+180 s on 2 s polls: `reinit` called exactly 4 times (t0, t0+60, t0+120, t0+180 s); with reads recovering at t0+30 s, no further `reinit`.
  - `fr_6_ac3_failed_reinit_keeps_trying` – `reinit` itself fails: still at most once per minute, poll keeps returning `Some(None)`, no panic.
  - `fr_6_earlier_instant_does_not_panic` – `poll(t0)` then `poll(t0 - 1 s)` style call returns without panic.
- **Done**: check command green.
- **Covers**: FR-6 AC2 (2 s), AC3, AC4 (normal read, read error, retry pacing).
- **Depends on**: S6-T1.

### S6-T3 – Fourth slot: GPU icon and tooltip; hidden when no adapter reports a temperature (NVML wording SUPERSEDED by S6-T5)
- **Files**: `src/app.rs`, `src/main.rs`, `src/text.rs`, `src/sources/gpu.rs` (remove the dead-code allow).
- **What**:
  - `Metric::Gpu` appended as id 4 (`Metric::ALL` = `[Cpu, Ram, Timer, Gpu]`), so the timer keeps id 3 and Windows keeps the user's pinned icons (`uID` is part of the identity). `State::slots` grows to 4; the GPU slot starts with «–» and `text::gpu_tip(None)`, **not visible**.
  - `text::gpu_tip(Option<u32>) -> String`: «GPU: 54 °C» / «GPU: –» (Q4).
  - `State` gains `gpu: Option<gpu::Gpu>`; `State::new()` keeps it `None`, so every existing test is unchanged in meaning. `State::set_gpu(g: Gpu)` stores it and makes the slot visible.
  - Testable `State::gpu_to(now, apply)`: `gpu.poll(now, log)`; `None` → nothing; `Some(v)` → `update_to(Metric::Gpu, format_value(v), gpu_tip(v), apply)`. `State::tick` calls it with `Instant::now()` and `tray::modify`.
  - `main::run`: after `State::new()`, `match gpu::D3dkmtTemp::open() (was NvmlTemp, SUPERSEDED by S6-T5)` – ok → `state.set_gpu(Gpu::new(Box::new(t), GPU_INTERVAL, GPU_RETRY))`; error → exactly one `log::log("INFO", …)` line («gpu source disabled: …»), no dialog, slot stays hidden (AC1). Then the existing "add every visible slot" loop.
  - `menu_items` takes `[bool; 4]` (from `Metric::ALL` in `wnd_proc`) and still lists only CPU and RAM checkboxes (Q2 default). `toggle`'s "last visible icon" rule counts the GPU slot like any other; `readd`, `restyle_to`, `WM_DESTROY` already iterate all slots / ids.
  - Existing tests adapted, not weakened: `fr_2_ac5_restyle_only_when_style_differs` still expects 3 `apply` calls (GPU slot hidden in `State::new()`); `fr_1_2_metric_ids_are_distinct` covers all four and checks `Metric::Timer.id() == 3`; `fr_5_ac4_menu_items_order` passes a 4-element array, same expected items.
- **Tests (unit)**:
  - `fr_6_ac1_init_error_hides_icon` (in `app.rs`, `gdi_lock`) – `State::new()` without `set_gpu`: GPU slot not visible; `gpu_to` for 10 s of ticks calls no `apply`; `restyle_to` with another colour calls `apply` 3 times (not for GPU).
  - `fr_6_ac4_fake_read_shows_value` (in `app.rs`, `gdi_lock`) – `set_gpu` with a fake returning 54, 54, 55: slot visible, text «54» then «55», tip «GPU: 55 °C»; redraw count 2 for 3 reads (redraw only on change).
  - `fr_6_ac3_fake_error_shows_dash` (in `app.rs`, `gdi_lock`) – fake returns 54 then an error: text «–», tip «GPU: –», slot stays visible.
  - `fr_6_gpu_tip_format` (in `text.rs`) – exact strings for 54 and `None`; `gpu_tip(Some(u32::MAX))` ≤ 127 UTF-16 units.
  - `fr_1_2_metric_ids_are_distinct` (extended) – four distinct non-zero ids, timer still 3.
- **Done**: check command green; `cargo run` on the author's PC shows four icons, the fourth the GPU temperature with tooltip «GPU: N °C».
- **Covers**: FR-6 AC1, AC3 (app part), AC4 (init error → icon hidden), §2 "fourth icon", performance rule "redraw only on change".
- **Depends on**: S6-T2.
- **Check by hand**: GPU icon appears with a plausible value; survives an Explorer restart; «Выход» removes all four icons; on a PC without an adapter reporting a temperature only three icons and one INFO log line.

### S6-T4 – Manual checks of FR-6 and the memory measurement
- **Files**: `docs/decisions.md` (results), `docs/questions.md` (only if Private Bytes exceed 10 MB: ask, then a new task).
- **What**:
  - The user compares the icon with the NVIDIA app / driver panel or HWiNFO under idle and load (within ±1–2 °C, the 2 s cadence explains short lags).
  - Windows Sandbox (no adapter with a temperature): no GPU icon, no dialog, one log line in `%LOCALAPPDATA%\traypulse\traypulse.log`.
  - Task Manager / Process Explorer: Private Bytes before (stage 5 build) and after (stage 6 build) after 15 minutes and after one hour; record both numbers in `docs/decisions.md`. Over 10 MB is a new question (options in Risks), not a fix inside this task.
  - Optional if possible: a driver update or `Disable device` in Device Manager while running (needs admin – the user decides) shows «–» and recovers within about a minute.
- **Tests**: none new.
- **Done**: numbers recorded, user confirmed every item of the list below.
- **Covers**: FR-6 AC5, NFR-1 at this stage.
- **Depends on**: S6-T3.

### S6-T5 – D3DKMT temperature source replaces NVML (supersedes the NVML parts of S6-T1, Q1, Q3)
- **Why**: `nvml.dll` costs ~19 MB Private Bytes (limit 10 MB, NFR-1); user approved D3DKMT on 2026-11-26.
- **Files**: `Cargo.toml` (drop `nvml-wrapper`, add feature `Wdk_Graphics_Direct3D`), `src/error.rs` (`Error::Nvml` -> `Error::Gpu(&'static str)`), `src/sources/gpu.rs` (`D3dkmtTemp` replaces `NvmlTemp`), `src/main.rs` (no `SetDefaultDllDirectories`), `src/app.rs` (test fake).
- **What**: init enumerates adapters once, keeps the first with temperature > 0 and closes the others; `read` queries only the kept handle, `Temperature / 10` rounded to nearest; read error or 0 closes it and returns an error; `reinit` re-enumerates; `Drop` closes the handle. No adapter at start: `main` creates no `Gpu` (icon hidden, one INFO line, no retries).
- **Tests**: `fr_6_gpu_error_display`, `fr_6_ac2_closed_wrapper_reads_error`, `fr_6_ac2_temperature_rounds_to_whole_degrees`, `fr_6_handle_leak_after_1000_reinit_cycles` (real OS calls, `GetProcessHandleCount`; runs on machines without a GPU too), existing `fr_6_ac1_init_error_hides_icon` covers never-worked-no-retry; other `fr_6_*` unchanged.
- **Covers**: FR-6 AC1-AC3, AC5 (memory).
- **Depends on**: S6-T3.

### S6-T6 – Memory re-measurement with D3DKMT
- Release build: Private Bytes after 15 s and after one hour recorded in `docs/decisions.md` (expect ~2 MB). Part of S6-T4 manual list.

## Check by hand (the stage is not closed without the user's confirmation)

- [ ] Fourth icon shows the GPU temperature; tooltip «GPU: N °C»; value matches the driver panel or HWiNFO (FR-6 AC5).
- [ ] The value changes no faster than every 2 s; the icon does not flicker when the temperature is stable.
- [ ] Windows Sandbox or a PC without an adapter reporting a temperature: three icons only, no dialog, exactly one log line about the disabled GPU source (FR-6 AC1, AC5). SKIPPED by the user on 2026-11-26; AC1 is covered by `fr_6_ac1_init_error_hides_icon` only. Revisit at FR-9 AC4 (release exe in Sandbox).
- [ ] Explorer restart brings back all four icons; «Выход» removes all four.
- [ ] hAdapter closed: handle count / GDI flat over time (GetProcessHandleCount does not see D3DKMT handles, so the unit test cannot catch a missing D3DKMTCloseAdapter).
- [ ] The timer icon keeps its pinned position after the update (id 3 unchanged).
- [ ] CPU and RAM can both be hidden; timer and GPU icons stay.
- [ ] Theme switch recolours all four icons.
- [ ] Optional: during a driver update / device disable the icon shows «–» and recovers within about a minute; the log has one error line per failure streak, not one per 2 s.
- [ ] Private Bytes ≤ 10 MB after one hour with the D3DKMT source on, idle CPU < 0.5 %, GDI objects flat; numbers recorded in `docs/decisions.md` (FR-6 AC5, NFR-1, NFR-2).

## Acceptance coverage

| AC | Automated | Manual |
| --- | --- | --- |
| FR-6 AC1 | S6-T3 (`fr_6_ac1_init_error_hides_icon`) | S6-T4 (Sandbox) |
| FR-6 AC2 | S6-T5 (`fr_6_ac2_*`: D3DKMT wrapper keeps only the adapter handle, rounding), S6-T2 (2 s) | – |
| FR-6 AC3 | S6-T2 (dash, pacing), S6-T3 (dash on the icon) | S6-T4 (optional driver update) |
| FR-6 AC4 | S6-T2 (fake: normal, error, pacing), S6-T3 (fake: init error, value) | – |
| FR-6 AC5 | – | S6-T4 |

## Open questions and risks

Q1 (needs your approval: new dependency)
Problem: FR-6 needs NVML. The spec (§6, §10) names the crate `nvml-wrapper`; CLAUDE.md says a new dependency needs approval and a memory/CPU check.
Options (pros/cons):
- (a) `nvml-wrapper` as the spec says. Pros: safe API, the AC wording (`Nvml::init`, `device_by_index`, `TemperatureSensor::Gpu`) maps one to one, `Drop` handles `nvmlShutdown`, maintained. Cons: about five extra crates incl. `thiserror` and a proc macro (longer cold build, larger `Cargo.lock`); loads every NVML symbol at init (a few hundred `GetProcAddress`, negligible memory); its `NvmlError` enters our `Error`.
- (b) Load `nvml.dll` ourselves via the `windows` crate (`LoadLibraryExW` + `GetProcAddress` for `nvmlInit_v2`, `nvmlDeviceGetHandleByIndex_v2`, `nvmlDeviceGetTemperature`, `nvmlShutdown`). Pros: no new crate, full control of the load flags (Q3). Cons: ~80 lines of our own `unsafe` FFI with hand-written signatures and return codes, contradicts the spec's default decision (needs a `docs/SPEC.md` change), more to review.
- Memory is not a differentiator: the Private Bytes cost is `nvml.dll` itself and whatever it loads from the driver, the same in (a) and (b). S6-T4 measures it.
Recommendation: (a), as the spec decided; revisit only if S6-T4 shows the wrapper itself costs memory (unlikely).
What is blocked: S6-T1 and everything after it.

Q2 (default applies unless you object)
Problem: FR-6 adds a GPU icon but no «GPU» menu checkbox (FR-4 added checkboxes only for CPU and RAM; FR-8 saves "visible icons").
Options: (a) no checkbox at this stage; the icon is visible whenever NVML works – follows the spec literally, no extra code; (b) add a «GPU» checkbox, shown only when the source is enabled – ~40 lines with tests, not in the spec.
Recommendation: (a); record in `docs/decisions.md`. If you want (b), it becomes one more task after S6-T3.
What is blocked: nothing (S6-T3 is written for (a)).

Q3 (needs a decision: security)
Problem: `Nvml::init()` loads the bare name `nvml.dll`, so Windows searches the exe's folder first. An exe started from Downloads could load a planted `nvml.dll` (DLL search-order hijacking). Current NVIDIA drivers place `nvml.dll` in `C:\Windows\System32`.
Options (pros/cons): (a) `Nvml::init()` as written in AC1 – simplest, but the hijack risk above; (b) `Nvml::builder().lib_path(<GetSystemDirectoryW>\nvml.dll).init()` – a few lines, loads only the system copy; very old drivers that put it only under `C:\Program Files\NVIDIA Corporation\NVSMI` would be treated as "no NVIDIA" (icon hidden, one log line); (c) (b) with a fallback to the NVSMI folder – covers old drivers, a second path to maintain.
Recommendation: (b); it still satisfies AC1 ("init once at start"), the deviation from the literal `Nvml::init()` call is recorded in `docs/decisions.md`.
What is blocked: S6-T1 (`NvmlTemp::open`).

Q4 (default applies unless you object)
Problem: the GPU tooltip wording is not in the spec.
Options: (a) «GPU: 54 °C» / «GPU: –», same shape as «CPU: 7 %»; (b) «Температура GPU: 54 °C» – longer, more explicit.
Recommendation: (a); record in `docs/decisions.md`.
What is blocked: S6-T3 (`text::gpu_tip`).

Q5 (default applies unless you object)
Problem: AC3 says "re-initialization at most once per minute" but not when the first attempt happens, nor whether reads continue between attempts.
Options: (a) first re-init right after the first failed read, then at most every 60 s while reads keep failing; reads continue every 2 s in between (cheap, recovers as soon as the old handle works again); (b) first re-init only 60 s after the first failure – fewer calls during a driver update, slower recovery.
Recommendation: (a); S6-T2 tests encode it; record in `docs/decisions.md` together with `GPU_INTERVAL` / `GPU_RETRY` as constants until stage 8.
What is blocked: S6-T2.

Risks:
- NFR-1: `nvml.dll` may pull in further driver DLLs and push Private Bytes over 10 MB (the spec calls this the first place NFR-1 can fail). Mitigations if S6-T4 shows it, each a new question: measure with the GPU source off to confirm the cause; trim our own allocations; accept a documented exception. There is no way to keep the temperature and unload the DLL.
- Hardware-dependent behaviour (laptop with Optimus where the dGPU sleeps: NVML may wake it or return an error every 2 s) cannot be checked here; on a laptop the error path shows «–», which may look like a bug. Noted for the manual list if the user has such a laptop.
- `nvmlShutdown` during `reinit` while the driver is being replaced is not documented in detail; `Drop` ignores its errors, so the worst case is one more failed read.
- Init failure at start disables the source for the whole run (AC1); a driver installed later needs a program restart. Accepted by the spec.
- Cold build time grows with `nvml-wrapper`'s proc macro; run `cargo build` once before the first Stop hook (CLAUDE.md).
