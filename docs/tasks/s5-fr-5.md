# Stage 5 – Timer and stopwatch (FR-5)

Source: `docs/SPEC.md` §2 (one separate icon, time from the menu, Windows notification at the end), FR-5 AC1–AC7, §5 Data model (timer durations live in config – stage 8), §6 Integrations (internal, no admin), §7 NFR-1/2 and performance rules (redraw only if the shown value changed), §8 Testing (timer state machine is a unit test), §9 Stages (row 5), §10 Default decisions (notification is a tray balloon `NIF_INFO`) and the open question "timer behaviour after sleep" (decided here, see S5-T8).
Starting point: two slots `[Slot; 2]` (`Metric::{Cpu, Ram}`, ids 1, 2); `State::update_to` redraws only on a text change and calls `apply` only on a text or tip change; `State::tick` runs from `WM_TIMER` `POLL_TIMER_ID` (1 s). `classify` reads `WM_TRAY` only for `WM_CONTEXTMENU` and ignores the icon id (HIWORD of `lparam`). `MenuCommand::{Exit, ToggleCpu, ToggleRam}` with fixed ids; the menu items are built inside `main::wnd_proc`. `OwnedMenu::new(&[(u16, &str, bool)])` has no separators. `tray::copy_tip` fills a fixed `[u16; 128]`. `State::toggle` refuses to hide the last visible icon (decision 2026-11-25, "revisit at stage 5"). No `src/sources/timer.rs`.

Out of this stage (do not add): durations or timer visibility saved in a config file (FR-8; the list is a `const` until then), a custom duration input, sound, toast notifications or app registration (spec: tray balloon), several timers at once, hours on the icon, graphs, a `WM_POWERBROADCAST` sleep fix unless S5-T8 shows one is needed (then ask first).

## New dependencies / `windows` features

- No new crates.
- No new `windows` features expected (`Win32_UI_Shell`, `Win32_UI_WindowsAndMessaging` are enabled). Verify in the `windows` crate docs (Context7 / docs.rs 0.62) before coding the task that uses them; Context7 did not return these items during planning:
  - S5-T4: `NIN_SELECT`, `NIN_KEYSELECT` (expected in `Win32::UI::Shell`; under `NOTIFYICON_VERSION_4` the event is `LOWORD(lparam)`, the icon id `HIWORD(lparam)`).
  - S5-T5: `MF_SEPARATOR` for `AppendMenuW`.
  - S5-T6: `NOTIFYICONDATAW.szInfo` (`[u16; 256]`), `szInfoTitle` (`[u16; 64]`), `dwInfoFlags` (`NIIF_INFO`), `NIF_INFO`; check on learn.microsoft.com that `NIM_MODIFY` with only `NIF_INFO` leaves icon and tooltip untouched.
  - S5-T7: `KillTimer(Option<HWND>, usize) -> Result<()>`.

## Branches (size)

Estimated total is ~880 changed lines, over the 400–500 limit, so the stage ships as two MRs:

| MR | Branch | Tasks | Est. lines |
| --- | --- | --- | --- |
| 1 | `feat/fr-5-timer-core` | S5-T1, S5-T2, S5-T3 | ~430 |
| 2 | `feat/fr-5-timer-controls` (from `develop` after MR 1 is merged) | S5-T4 … S5-T8 | ~450 |

After MR 1 the tray shows a third icon «0» (stopwatch, stopped) with the tooltip «Секундомер: 0:00»; the state machine and formats are unit-tested but there is no way to start it yet. MR 2 brings the click, the menu, the notification, the exact end and the manual checks.

## Tasks

### S5-T1 – `timer.rs` state machine (pure, no OS calls) – DONE
- **Files**: `src/sources/timer.rs` (new), `src/sources/mod.rs` (`pub mod timer;`).
- **What**:
  - `pub enum Mode { Stopwatch, Countdown(Duration) }`.
  - Private `enum Run { Stopped, Running { since: Instant, acc: Duration }, Paused { acc: Duration }, Finished }`; `pub struct Timer { mode: Mode, run: Run }` with `Timer::new(mode)` (stopped) and `mode()`.
  - Every method takes `now: Instant` (spec): `toggle(now)` – stopped/paused → running, running → paused (adds `now - since` to `acc`), finished → running from zero (Q1 d); `reset(now)` → stopped, zero; `elapsed(now) -> Duration` (countdown: capped at the duration; finished = duration); `remaining(now) -> Option<Duration>` (`None` for the stopwatch, `saturating_sub`); `is_running()` / `is_paused()` for the tooltip.
  - `poll(now) -> bool`: a running countdown with `remaining == 0` moves to `Finished` and returns `true`; every other call returns `false` (the «finished» event fires once). The app calls it every tick.
  - `checked_duration_since` / `saturating_*` only, so an `Instant` earlier than `since` cannot panic.
  - `#[cfg_attr(not(test), allow(dead_code))]` on the module until S5-T3 wires it (same as S4-T1).
- **Tests (unit, in `timer.rs`, a fixed `t0 = Instant::now()` plus offsets, no `sleep`)**:
  - `fr_5_ac1_start_pause_start_adds_up` – start t0, pause t0+3 s, start t0+10 s, at t0+12 s `elapsed` = 5 s; while paused `elapsed` does not grow.
  - `fr_5_ac1_reset_zeroes` – after running and pausing, `reset` → `elapsed` 0, stopped; works from running and from finished too.
  - `fr_5_ac2_countdown_finishes_exactly_on_time` – 10 min countdown from t0: `poll(t0 + 10 min − 1 ns)` false, `poll(t0 + 10 min)` true, `poll` again (same and later instant) false; `remaining` 0 afterwards.
  - `fr_5_ac2_paused_countdown_does_not_finish` – pause before the end, `poll` far past the end → false; resume, finishes after the remaining time.
  - `fr_5_ac2_finished_toggle_restarts` – toggle in `Finished` starts the full duration again (Q1 d).
  - `fr_5_stopwatch_never_finishes` – `poll` after 1000 h → false, `remaining` → `None`.
  - `fr_5_earlier_instant_does_not_panic` – `elapsed(t0 - 1 s)` style call on a running timer returns `acc`, no panic.
- **Done**: check command green.
- **Covers**: FR-5 AC1, AC2 (state machine part).
- **Depends on**: –

### S5-T2 – Icon number and `m:ss` tooltip formats – DONE
- **Files**: `src/sources/timer.rs`, `src/text.rs`.
- **What**:
  - Pure `icon_value(&Timer, now) -> u32` in `timer.rs`:
    - countdown: `s = ceil(remaining in seconds)`; `s <= 60` → `s` (59.2 s → 60, spec), else `ceil(s / 60)` minutes (25:00 → 25, 24:01 → 25);
    - stopwatch: `s = floor(elapsed)`; `s < 60` → `s`, else `s / 60` (Q1 b);
    - capped at 999 so the icon has at most three glyphs (Q1 b).
    - The app draws it with the existing `render::format_value(Some(n))`.
  - Pure `clock(d: Duration, round_up: bool) -> String` in `timer.rs`: `m:ss`, minutes not padded, minutes not wrapped at 60 (`125:30`); countdown rounds up, stopwatch down (so the tooltip and icon agree).
  - `text::timer_tip(stopwatch: bool, paused: bool, clock: &str) -> String`: «Секундомер: 1:05», «Таймер: 24:59», paused adds « (пауза)» (Q1 c). Labels as `const` next to it.
- **Tests (unit)**:
  - `fr_5_ac3_tooltip_formats` (in `timer.rs`) – `clock` with round-up: 25:00, 1:00 (from 59.2 s), 0:59, 0:01 (from 0.3 s), 0:00; round-down for the stopwatch: 59.9 s → 0:59, 125 min 30 s → 125:30.
  - `fr_5_ac3_icon_minutes_then_seconds` (in `timer.rs`) – countdown remaining 25 min → 25, 24 min 1 s → 25, 60.5 s → 2, 60 s → 60, 59.2 s → 60, 1 s → 1, 0 → 0; stopwatch 0 → 0, 59.9 s → 59, 60 s → 1, 1000 h → 999.
  - `fr_5_ac3_timer_tip_fits_sz_tip` (in `text.rs`) – the longest tip (`timer_tip(false, true, clock(u64::MAX secs...))` style, at least `999:59` paused) is ≤ 127 UTF-16 units; exact strings for one stopwatch, one countdown and one paused case.
- **Done**: check command green.
- **Covers**: FR-5 AC3.
- **Depends on**: S5-T1.

### S5-T3 – Third slot: timer icon on the 1 s tick, no redraw while stopped – DONE
- **Files**: `src/app.rs`, `src/main.rs` (only `Metric::ALL` users, if any change), `src/sources/timer.rs` (remove the dead-code allow).
- **What**:
  - `Metric::Timer` (id 3), `Metric::ALL` and `State::slots` grow to 3; the timer slot starts visible with `format_value(Some(0))` and `timer_tip(true, false, "0:00")`. No menu checkbox for it (Q2).
  - `State` owns `timer: Timer` (starts as a stopped stopwatch, Q1 a).
  - Testable `State::timer_to(now, apply) -> Result<bool, Error>`: `timer.poll(now)` → `finished`; text from `icon_value`, tip from `clock` + `timer_tip`; `update_to(Metric::Timer, ...)`; returns `finished` (used in S5-T6). `State::tick` calls it with `Instant::now()` and `tray::modify`.
  - The existing «last visible icon» rule in `toggle` stays unchanged: with the always-visible timer icon both CPU and RAM can now be hidden (decision to record, Q2).
  - Existing tests adapted, not weakened: `fr_2_ac5_restyle_only_when_style_differs` expects one `apply` per visible slot (now 3); `fr_4_toggle_visibility` now hides CPU and then RAM (`Some(false)` both) and checks the timer slot stays visible; `fr_1_2_metric_ids_are_distinct` covers all three.
- **Tests (unit, in `app.rs`, `render::gdi_lock()`)**:
  - `fr_5_ac6_stopped_timer_not_redrawn` – fresh `State`, `timer_to` for 120 consecutive seconds (`t0 + n s`): zero `apply` calls, timer icon handle unchanged.
  - `fr_5_ac6_running_countdown_redraws_only_on_change` – countdown 2 min started at t0, `timer_to` at every second up to t0+130 s: redraw count equals the number of distinct `icon_value` results (2 → 60 … 1 → 0), `apply` count equals redraws plus tip-only changes, `finished` true exactly once.
- **Done**: check command green; `cargo run` shows three icons, the third «0» with tooltip «Секундомер: 0:00».
- **Covers**: FR-5 AC6, AC2 (event once, app part), §2 "one separate icon".
- **Depends on**: S5-T2. MR 1 ends here.
- **Check by hand**: the third icon appears and survives an Explorer restart; «Выход» removes all three; CPU and RAM can both be hidden, the timer icon stays.

### S5-T4 – Left click on the timer icon starts and pauses – DONE
- **Files**: `src/app.rs`, `src/main.rs`.
- **What**:
  - `classify`: `WM_TRAY` with `LOWORD(lparam)` = `NIN_SELECT` or `NIN_KEYSELECT` and `HIWORD(lparam)` = `Metric::Timer.id()` → `Event::TimerToggle`; a click on CPU or RAM → `None`.
  - `main`: `with_state(|s| { s.timer.toggle(now); s.refresh_timer(hwnd) })` – `refresh_timer` is the thin wrapper over `timer_to` with `Instant::now()` and `tray::modify`, so the icon changes at once, not on the next tick.
  - `State::toggle_timer(now)` (or a direct `pub` method on the field) keeps the timer private to `app.rs`.
- **Tests (unit, in `app.rs`)**:
  - `fr_5_ac4_select_on_timer_icon_maps_to_toggle` – `NIN_SELECT` and `NIN_KEYSELECT` with id 3 → `Some(Event::TimerToggle)`; same events with ids 1, 2 → `None`; `WM_CONTEXTMENU` on id 3 still → `ShowMenu`.
  - `fr_5_ac4_toggle_shows_at_once` (`gdi_lock`) – stopped stopwatch, toggle at t0, `timer_to(t0)` → tip changes from paused/stopped to running form (`apply` called once).
- **Done**: check command green.
- **Covers**: FR-5 AC4 (left click part).
- **Depends on**: S5-T3 (MR 2 starts here).
- **Check by hand**: one left click starts, the next pauses (tooltip shows « (пауза)»); keyboard (Win+B, arrows, Enter on the timer icon) does the same; left click on CPU/RAM does nothing.

### S5-T5 – Menu: stopwatch, timer for N minutes, reset – DONE
- **Files**: `src/app.rs`, `src/main.rs`, `src/tray.rs`, `src/text.rs`, `docs/decisions.md`.
- **What**:
  - `pub const TIMER_MINUTES: [u32; 6] = [5, 10, 15, 25, 45, 60];` in `app.rs` (config at stage 8, Q3; record in `docs/decisions.md` like `POLL_INTERVAL_MS`).
  - `MenuCommand` gains `Stopwatch`, `Reset`, `Countdown(u8)` (index into `TIMER_MINUTES`, id `100 + index`); `from_id` accepts only indexes inside the list.
  - Texts in `text.rs`: `MENU_STOPWATCH = "Секундомер"`, `MENU_RESET = "Сброс"`, `timer_item(minutes) -> String` = «Таймер N мин» (Q3).
  - `OwnedMenu::new` items become `(u16, &str, bool)` as now plus a separator for id 0 (`MF_SEPARATOR`), so no new type.
  - Pure `app::menu_items(visible: [bool; 3]) -> Vec<(u16, String, bool)>` moves the item list out of `wnd_proc`: «Секундомер», «Таймер 5 мин» … «Таймер 60 мин», «Сброс», separator, «CPU», «RAM», separator, «Выход». No check mark on the current mode (not in spec).
  - Choosing «Секундомер» or «Таймер N мин» replaces the timer with the new mode and starts it at once (Q1 e); «Сброс» calls `reset`. Each calls `refresh_timer` right away.
- **Tests (unit)**:
  - `fr_5_ac4_menu_commands_round_trip` (in `app.rs`) – `from_id(c.id())` for every command including all six `Countdown(i)`; all ids distinct and non-zero; `Countdown` id for an index past the list → `None`; `WM_COMMAND` maps to `Event::Command(..)`. Replaces `fr_4_menu_commands_round_trip` by extending it (same assertions kept).
  - `fr_5_ac4_menu_items_order` (in `app.rs`) – `menu_items([true, false, true])`: texts in the order above, durations from `TIMER_MINUTES`, CPU checked, RAM unchecked, separators where listed.
  - `fr_5_ac4_choose_countdown_starts` (in `app.rs`, `gdi_lock`) – command `Countdown(3)` at t0 → mode is 25 min countdown, running; icon text «25»; `Reset` → stopped, text back to the full duration «25».
  - `fr_5_menu_separator` (in `tray.rs`) – `OwnedMenu::new(&[(1, "x", false), (0, "", false)])`; `GetMenuItemCount` is 2 and `GetMenuState(.., 1, MF_BYPOSITION)` has `MF_SEPARATOR` (verify signatures first).
- **Done**: check command green.
- **Covers**: FR-5 AC4 (menu part; list from config deferred to stage 8 per Q3).
- **Depends on**: S5-T4.
- **Check by hand**: menu shows the groups with separators; «Таймер 5 мин» starts a 5 min countdown at «5»; «Секундомер» starts from «0»; «Сброс» stops and shows the start value; the menu still closes on a click outside.

### S5-T6 – Notification at the end (`NIF_INFO`) – DONE
- **Files**: `src/tray.rs`, `src/app.rs`, `src/text.rs`.
- **What**:
  - `tray::copy_tip` becomes `copy_wide::<N>(s) -> [u16; N]` (truncate to `N − 1`, NUL-terminated); `szTip` uses `N = 128` as before.
  - `tray::notify(hwnd, id, title, body) -> Result<(), Error>`: `NIM_MODIFY`, `uFlags = NIF_INFO`, `dwInfoFlags = NIIF_INFO`, `szInfoTitle` (64), `szInfo` (256).
  - Texts: `NOTIFY_TITLE = "Таймер"`, `notify_body(minutes) -> String` = «Таймер на N мин завершён» (Q3).
  - `State::tick` (and `refresh_timer`): when `timer_to` returns `true`, call `tray::notify` once; a failure is logged, not retried.
- **Tests (unit)**:
  - `fr_5_ac5_copy_wide_truncates` (in `tray.rs`) – `N = 64` and `N = 256`: short string copied with NUL, 500-char string truncated to `N − 1` units, last unit 0. `fr_1_2_tip_fits_sz_tip` stays and passes through `copy_wide::<128>`.
  - `fr_5_ac5_notify_texts_fit` (in `text.rs`) – `NOTIFY_TITLE` ≤ 63 units, `notify_body(u32::MAX)` ≤ 255 units, exact text for 25.
  - `fr_5_ac5_notification_once` (in `app.rs`, `gdi_lock`) – drive `timer_to` past the end three times with a counting notifier: one notification. (`timer_to` returns `finished`; the counting closure stands in for `tray::notify`.)
- **Done**: check command green.
- **Covers**: FR-5 AC5, AC2 (event once, end to end).
- **Depends on**: S5-T5.
- **Check by hand**: a 5 min timer shows one balloon «Таймер / Таймер на 5 мин завершён»; with Do Not Disturb on, note whether it appears in the notification centre.

### S5-T7 – Exact end: one-shot timer for the countdown end – DONE
- **Files**: `src/app.rs`, `src/main.rs`, `src/sources/timer.rs` (if a helper is needed).
- **What** (Q4 default b):
  - `const END_TIMER_ID: usize = 2;` `classify` maps `WM_TIMER` with it to `Event::Tick` as well.
  - Pure `end_delay_ms(&Timer, now) -> Option<u32>`: running countdown → remaining rounded up to whole ms (at least 1), else `None`.
  - After every timer toggle / menu start: `Some(ms)` → `SetTimer(hwnd, END_TIMER_ID, ms)` (same id replaces a pending one); on any `WM_TIMER` with `END_TIMER_ID` → `KillTimer` then the normal tick. A stale fire after a pause or reset is harmless: `poll` returns `false`.
- **Tests (unit)**:
  - `fr_5_ac7_end_delay` (in `timer.rs` or `app.rs`) – running 10 min from t0 at t0+1.5 s → 598 500; paused → `None`; stopwatch → `None`; 0.2 ms left → 1.
  - `fr_5_ac7_end_timer_maps_to_tick` (in `app.rs`) – `WM_TIMER` with `END_TIMER_ID` → `Some(Event::Tick)`; ids 1 and 2 distinct.
- **Done**: check command green.
- **Covers**: FR-5 AC7 (precision part: the end is not up to one tick late).
- **Depends on**: S5-T6.

### S5-T8 – Manual checks of FR-5 and the sleep decision
- **Files**: `docs/decisions.md`, `docs/SPEC.md` §10 (move the sleep bullet to resolved), `docs/questions.md` (only if a fix is needed: ask first, then a new task).
- **What**:
  - The user runs a 10-minute timer next to a phone stopwatch, started on the same click; difference at the end < 1 s.
  - Sleep: start a 10-minute timer, put the PC to sleep for ~2 minutes, wake: record whether the sleep time was counted (`Instant` is `QueryPerformanceCounter` on Windows; whether it advances during sleep is exactly what is checked) and whether a countdown that ended during sleep notifies right after wake. Record the observed behaviour and whether it needs a fix in `docs/decisions.md`; a fix (e.g. `SystemTime` or `WM_POWERBROADCAST`) is a new question, not part of this task.
- **Tests**: none new.
- **Done**: decision recorded, user confirmed every item of the list below.
- **Covers**: FR-5 AC7, SPEC §10 open question "timer after sleep".
- **Depends on**: S5-T7.

## Check by hand (the stage is not closed without the user's confirmation)

- [ ] Third icon (timer) appears at start with «0» and tooltip «Секундомер: 0:00»; returns after an Explorer restart; «Выход» removes all three icons.
- [ ] Left click on the timer icon starts and pauses; keyboard select does the same; left click on CPU/RAM does nothing.
- [ ] Menu: «Секундомер», «Таймер 5/10/15/25/45/60 мин», «Сброс», separators, «CPU», «RAM», «Выход»; each timer item starts the right countdown at once.
- [ ] Countdown icon shows minutes rounded up («25», then «24» after the first minute), seconds in the last minute («60» … «1»), «0» at the end; tooltip `m:ss` matches.
- [ ] Stopped and paused timer icon does not flicker; a running timer redraws only when the number changes.
- [ ] FR-5 AC5: one balloon at the end; with Do Not Disturb noted where it goes.
- [ ] FR-5 AC7: 10-minute timer within 1 s of a phone.
- [ ] FR-5 AC7: sleep behaviour observed and written to `docs/decisions.md`.
- [ ] CPU and RAM can both be hidden; the timer icon always stays.
- [ ] Theme switch recolours all three icons without restart.
- [ ] Enter and Space each toggle the timer once (Enter may double-fire under NOTIFYICON_VERSION_4).
- [ ] Hover the timer icon after the balloon: the tooltip still shows.
- [ ] Task Manager details after 15 minutes with a running stopwatch: Private Bytes ≤ 10 MB, GDI objects flat, idle CPU < 0.5 %.

## Acceptance coverage

| AC | Automated | Manual |
| --- | --- | --- |
| FR-5 AC1 | S5-T1 | – |
| FR-5 AC2 | S5-T1 (machine), S5-T3, S5-T6 (once end to end) | – |
| FR-5 AC3 | S5-T2 | S5-T8 list |
| FR-5 AC4 | S5-T4 (click), S5-T5 (menu) | S5-T4, S5-T5 |
| FR-5 AC5 | S5-T6 (texts, once) | S5-T6 |
| FR-5 AC6 | S5-T3 | S5-T8 list |
| FR-5 AC7 | S5-T7 (end delay) | S5-T8 |

## Open questions and risks

Q1 (defaults apply unless you object)
Problem: the spec does not fix several timer UX details.
Options / defaults: (a) at start the timer is a stopped stopwatch showing «0»; (b) the stopwatch icon shows seconds during the first minute, then whole minutes, capped at 999; (c) tooltip «Секундомер: 1:05» / «Таймер: 24:59», « (пауза)» when paused; (d) a click on a finished countdown starts it again from the full duration; (e) choosing a menu item starts it at once (one click instead of two). Alternatives: (a) start with the last chosen countdown – needs config (stage 8); (d) a click does nothing until «Сброс» – an extra step; (e) choose only, start with a left click – two actions.
Recommendation: (a)–(e) as listed; record in `docs/decisions.md`.
What is blocked: S5-T1 (d), S5-T2 (b, c), S5-T3 (a), S5-T5 (e).

Q2 (default applies unless you object)
Problem: the spec adds a timer icon but no menu checkbox for it; the stage 4 rule "the last visible icon cannot be hidden" was to be revisited now.
Options: (a) timer icon always visible, no checkbox; the existing rule then lets CPU and RAM both be hidden, no code change – the menu is always reachable; (b) add a «Таймер» checkbox – not in the spec, the old rule keeps one icon; visibility is saved only at stage 8 anyway.
Recommendation: (a); record in `docs/decisions.md`.
What is blocked: S5-T3.

Q3 (default applies unless you object)
Problem: AC4 says the durations come "from config", but config is FR-8 (stage 8); menu and notification wording is not in the spec.
Options: (a) `const TIMER_MINUTES` in `app.rs` until stage 8, same as `POLL_INTERVAL_MS`; texts «Секундомер», «Таймер N мин», «Сброс», balloon «Таймер» / «Таймер на N мин завершён»; (b) pull a minimal config forward – FR-8 scope.
Recommendation: (a); record in `docs/decisions.md`.
What is blocked: S5-T5, S5-T6.

Q4 (default applies unless you object)
Problem: AC7 wants < 1 s against a phone, but the 1 s poll tick only notices the end up to ~1 s (plus `WM_TIMER` coalescing) late.
Options: (a) rely on the 1 s tick – no extra code, the end is on average 0.5 s and at worst over 1 s late; (b) one-shot `SetTimer` for the exact end (S5-T7, ~70 lines incl. tests), stale fires are harmless; (c) poll faster while a timer runs – more wakeups, against NFR-2.
Recommendation: (b). If you prefer (a), S5-T7 is dropped and AC7 is judged by hand only.
What is blocked: S5-T7.

Risks:
- Sleep: whether `Instant` (QPC) advances during sleep is not documented clearly enough to rely on; S5-T8 measures it, a fix becomes a separate question.
- Do Not Disturb / Focus suppresses balloons; AC7 already says to check it. Windows 11 shows `NIF_INFO` balloons as toasts from "traypulse" without registration; the look cannot be checked from the terminal.
- A double click sends two `NIN_SELECT`s (start, then pause); accepted, noted in the check list.
- `NIN_SELECT` arrives only under `NOTIFYICON_VERSION_4` (already set in `tray::add`); if `NIM_SETVERSION` fails the icon is removed anyway.
- Three icons and a redraw per second while the stopwatch runs in its first minute or the countdown in its last: same GDI path as CPU/RAM, covered by the existing leak test and the manual 15-minute check.
- `MenuCommand::Countdown(u8)` ties ids to list positions; when stage 8 makes the list configurable, ids stay `100 + index`, so the menu must be rebuilt from the same list it is matched against (it is, on every right click).
