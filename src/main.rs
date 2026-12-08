#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod autostart;
mod config;
mod error;
mod font;
mod grids;
mod log;
mod logo;
mod render;
mod sources;
mod text;
mod theme;
mod tray;

use app::{Change, Event, MenuArt, MenuCommand, Metric, State};
use error::Error;
use sources::gpu;
use sources::mouse::{self, MouseThread, Update};
use std::cell::{Cell, RefCell};
use std::time::Instant;
use windows::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::WindowsAndMessaging::{
    CW_USEDEFAULT, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW,
    KillTimer, MSG, PostMessageW, PostQuitMessage, RegisterClassW, RegisterWindowMessageW,
    SetTimer, WINDOW_EX_STYLE, WM_DESTROY, WNDCLASSW, WS_OVERLAPPED,
};
use windows::core::{PCWSTR, w};

/// Class of the hidden window; the installer finds the running app by it (`installer/traypulse.iss`).
const WINDOW_CLASS: PCWSTR = w!("traypulse-window");
const SINGLE_INSTANCE_NAME: &str = r"Local\traypulse-single-instance";

thread_local! {
    /// Set once before the message loop; the window procedure runs on this thread only.
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
    /// Registered `TaskbarCreated` id; kept apart from `STATE` so the message is recognised
    /// even while the state is taken out.
    static TASKBAR_CREATED: Cell<u32> = const { Cell::new(0) };
}

/// Holds the named mutex; released on drop.
struct SingleInstance(HANDLE);

impl SingleInstance {
    /// `Ok(None)` means another holder of `name` already exists.
    fn acquire(name: &str) -> Result<Option<SingleInstance>, Error> {
        let wide: Vec<u16> = name.encode_utf16().chain(Some(0)).collect();
        // SAFETY: `wide` is a NUL-terminated UTF-16 string that outlives the call.
        let handle = unsafe { CreateMutexW(None, false, PCWSTR(wide.as_ptr()))? };
        // SAFETY: read right after CreateMutexW, before any other Win32 call on this thread.
        let exists = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
        let guard = SingleInstance(handle);
        // On `exists` the guard drops here and closes our duplicate handle.
        Ok(if exists { None } else { Some(guard) })
    }
}

impl Drop for SingleInstance {
    fn drop(&mut self) {
        // SAFETY: the handle was returned by CreateMutexW and is closed exactly once.
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

/// Runs `f` on the state taken out of `STATE`, then puts it back. Nothing stays borrowed during
/// `f`, so a message dispatched while `Shell_NotifyIconW` waits for Explorer re-enters `wnd_proc`
/// safely. Returns false (and does not run `f`) when the state is taken; the caller decides
/// whether to drop the message or repost it. `f` must not pump posted messages (no message loop,
/// no `PeekMessage`): the `WM_APP_MOUSE` repost would be redelivered at once and busy-loop.
fn with_state(f: impl FnOnce(&mut State)) -> bool {
    let Some(mut s) = STATE.take() else {
        return false;
    };
    f(&mut s);
    STATE.set(Some(s));
    true
}

/// Sets the one-shot timer for the exact end of a running countdown (the same id replaces a
/// pending one) and kills it when nothing is running, so pause/reset leave no stale timer. A
/// `SetTimer` failure only means the end is noticed by the 1 s tick instead.
fn arm_end_timer(s: &State, hwnd: HWND) {
    match s.end_delay(Instant::now()) {
        Some(ms) => {
            // SAFETY: our own window on this thread, no callback (WM_TIMER).
            if unsafe { SetTimer(Some(hwnd), app::END_TIMER_ID, ms, None) } == 0 {
                log::log("ERROR", &windows::core::Error::from_thread().to_string());
            }
        }
        // SAFETY: our own window and timer id; failing when no such timer exists is fine.
        None => _ = unsafe { KillTimer(Some(hwnd), app::END_TIMER_ID) },
    }
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let event = app::classify(msg, wparam, lparam, TASKBAR_CREATED.get());
    match event {
        Some(Event::TaskbarCreated) => {
            // Re-entered during a Shell call: repost, or the icons would stay lost after the
            // Explorer restart. Delivery (send or post) is not documented; reposting is safe for both.
            if !with_state(|s| s.readd(hwnd)) {
                // SAFETY: our own window; the message is the one received unchanged.
                let _ = unsafe { PostMessageW(Some(hwnd), msg, wparam, lparam) };
            }
            return LRESULT(0);
        }
        Some(Event::StyleChanged) => {
            with_state(|s| {
                if let Err(e) = s.restyle(hwnd) {
                    log::log("ERROR", &e.to_string());
                }
            });
            return LRESULT(0);
        }
        Some(Event::Tick) => {
            if wparam.0 == app::END_TIMER_ID {
                // Timer only, no CPU/RAM sample. The message may come a few ms before the end:
                // re-arm while a countdown still runs. If the state is taken, the 1 s poll covers it.
                with_state(|s| {
                    s.refresh_timer(hwnd);
                    arm_end_timer(s, hwnd);
                });
            } else {
                with_state(|s| s.tick(hwnd));
            }
            return LRESULT(0);
        }
        Some(Event::TimerToggle) => {
            with_state(|s| {
                s.toggle_timer(Instant::now());
                s.refresh_timer(hwnd);
                arm_end_timer(s, hwnd);
            });
            return LRESULT(0);
        }
        Some(Event::ShowMenu { x, y }) => {
            // No state: re-entered during a Shell call; the user can right-click again.
            // The bitmaps stay in the state's cache; the menu only borrows the handles.
            let Some((icons, minutes, style, art)) = STATE.with_borrow_mut(|s| {
                s.as_mut().map(|s| {
                    let art = s.menu_icons();
                    let art = MenuArt::ALL.map(|a| art.handle(a));
                    (
                        s.config.icons,
                        s.config.timer_minutes.clone(),
                        s.config.icon_style,
                        art,
                    )
                })
            }) else {
                return LRESULT(0);
            };
            let items = app::menu(icons, &minutes, autostart::menu_checked(), style, |a| {
                art[a as usize]
            });
            match tray::OwnedMenu::build(&items) {
                Ok(menu) => tray::show_menu(hwnd, &menu, x, y),
                Err(e) => log::log("ERROR", &e.to_string()),
            }
            return LRESULT(0);
        }
        Some(Event::Command(MenuCommand::Toggle(metric))) => {
            with_state(|s| {
                let Some(change) = s.toggle(metric) else {
                    return;
                };
                match change {
                    Change::Add => {
                        let slot = &s.slots[metric as usize];
                        if let Err(e) = tray::add(hwnd, slot.id, &slot.icon, &slot.tip) {
                            log::log("ERROR", &e.to_string());
                            // Stay hidden, so the remaining icons cannot be hidden into an empty tray.
                            s.set_visible(metric, false);
                            return;
                        }
                    }
                    Change::Delete => tray::delete(hwnd, s.slots[metric as usize].id),
                    Change::Quiet => {}
                }
                s.save_config();
            });
            return LRESULT(0);
        }
        Some(Event::Command(
            c @ (MenuCommand::Stopwatch | MenuCommand::Reset | MenuCommand::Countdown(_)),
        )) => {
            with_state(|s| {
                s.timer_command(c, Instant::now());
                s.refresh_timer(hwnd);
                arm_end_timer(s, hwnd);
            });
            return LRESULT(0);
        }
        Some(Event::Command(c @ (MenuCommand::Shapes | MenuCommand::Digits))) => {
            let next = if c == MenuCommand::Shapes {
                config::IconStyle::Shapes
            } else {
                config::IconStyle::Digits
            };
            with_state(|s| {
                // Choosing the active mode: nothing to redraw or save.
                if s.config.icon_style == next {
                    return;
                }
                match s.set_icon_style(next, |id, icon, tip| tray::modify(hwnd, id, icon, tip)) {
                    Ok(()) => s.save_config(),
                    Err(e) => log::log("ERROR", &e.to_string()),
                }
            });
            return LRESULT(0);
        }
        Some(Event::Command(MenuCommand::About)) => {
            // Outside `with_state`: the modal loop keeps dispatching ticks and tray messages.
            let body = text::about_text(env!("CARGO_PKG_VERSION"), env!("CARGO_PKG_REPOSITORY"));
            tray::about_box(hwnd, text::ABOUT_CAPTION, &body);
            return LRESULT(0);
        }
        Some(Event::Command(MenuCommand::ToggleAutostart)) => {
            autostart::toggle_from_menu();
            return LRESULT(0);
        }
        Some(Event::Command(MenuCommand::Exit)) => {
            // WM_DESTROY below deletes every icon (NIM_DELETE) and ends the loop.
            // SAFETY: destroys our own window from its own thread.
            unsafe {
                let _ = DestroyWindow(hwnd);
            }
            return LRESULT(0);
        }
        Some(Event::Mouse(Update::Absent)) => {
            let mut secs = 0;
            with_state(|s| secs = s.config.mouse_interval_s);
            log::log(
                "INFO",
                &format!("mouse source: dongle not found, searching every {secs} s"),
            );
            return LRESULT(0);
        }
        Some(Event::Mouse(u)) => {
            let done = with_state(|s| {
                let shown = s.mouse_to(u, |id, icon, tip| tray::modify(hwnd, id, icon, tip));
                if shown {
                    let slot = &mut s.slots[Metric::Mouse as usize];
                    if let Err(e) = tray::add(hwnd, slot.id, &slot.icon, &slot.tip) {
                        log::log("ERROR", &e.to_string());
                        // Hidden again: the next update retries the first show.
                        slot.visible = false;
                    }
                }
            });
            // Dock/undock reports come only once, so a dropped one would leave a stale icon.
            if !done {
                // SAFETY: our own window; the message is the one received unchanged.
                let _ = unsafe { PostMessageW(Some(hwnd), msg, wparam, lparam) };
            }
            return LRESULT(0);
        }
        None => {}
    }
    if msg == WM_DESTROY {
        for m in Metric::ALL {
            tray::delete(hwnd, m.id());
        }
        // SAFETY: plain Win32 call on the UI thread.
        unsafe { PostQuitMessage(0) };
        return LRESULT(0);
    }
    // SAFETY: forwards the arguments received from the system unchanged.
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

/// Hidden top-level window (not HWND_MESSAGE: those miss the `TaskbarCreated` broadcast).
fn create_window() -> Result<HWND, Error> {
    // SAFETY: plain Win32 calls; the class name is a static NUL-terminated string.
    unsafe {
        let instance = GetModuleHandleW(None)?.into();
        let class = WNDCLASSW {
            lpfnWndProc: Some(wnd_proc),
            hInstance: instance,
            lpszClassName: WINDOW_CLASS,
            ..Default::default()
        };
        if RegisterClassW(&class) == 0 {
            return Err(windows::core::Error::from_thread().into());
        }
        Ok(CreateWindowExW(
            WINDOW_EX_STYLE(0),
            class.lpszClassName,
            PCWSTR::null(),
            WS_OVERLAPPED,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            None,
            None,
            Some(instance),
            None,
        )?)
    }
}

fn run() -> Result<(), Error> {
    let Some(_guard) = SingleInstance::acquire(SINGLE_INSTANCE_NAME)? else {
        return Ok(());
    };
    let hwnd = create_window()?;
    // SAFETY: static NUL-terminated name.
    let taskbar_created = unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) };
    TASKBAR_CREATED.set(taskbar_created);
    let path = config::default_path();
    let config = match &path {
        Some(p) => config::load(p, log::log),
        None => {
            log::log("INFO", "APPDATA is not set: default settings");
            config::Config::default()
        }
    };
    let poll_ms = config.poll_interval_ms;
    let mouse_interval = config.mouse_interval();
    let mut state = State::new(config)?;
    state.config_path = path;
    // Once at start (FR-6 AC1): on failure the GPU icon stays hidden, no dialog, no retries
    // (only an adapter that worked before is re-initialised, inside `Gpu`).
    match gpu::D3dkmtTemp::open() {
        Ok(t) => state.set_gpu(gpu::Gpu::new(
            Box::new(t),
            state.config.gpu_interval(),
            gpu::GPU_RETRY,
        )),
        Err(e) => log::log("INFO", &format!("gpu source disabled: {e}")),
    }
    for slot in state.slots.iter().filter(|s| s.visible) {
        // A failed add is not fatal: TaskbarCreated re-adds the icons.
        if let Err(e) = tray::add(hwnd, slot.id, &slot.icon, &slot.tip) {
            log::log("ERROR", &e.to_string());
        }
    }
    STATE.set(Some(state));
    // SAFETY: our own window on this thread, no callback (WM_TIMER); dies with the window.
    if unsafe { SetTimer(Some(hwnd), app::POLL_TIMER_ID, poll_ms, None) } == 0 {
        // Not fatal: icons stay «–».
        log::log("ERROR", &windows::core::Error::from_thread().to_string());
    }
    // After `STATE` is set, so an early update is not reposted in a loop. Dropped after the
    // loop (window gone, late posts fail silently): sets the stop event and joins.
    let hwnd_raw = hwnd.0 as isize;
    let _mouse = match MouseThread::spawn(mouse_interval, move |u| {
        // SAFETY: plain post to our window handle; fails silently once it is destroyed.
        let _ = unsafe {
            PostMessageW(
                Some(HWND(hwnd_raw as _)),
                app::WM_APP_MOUSE,
                WPARAM(mouse::encode(u)),
                LPARAM(0),
            )
        };
    }) {
        Ok(t) => Some(t),
        Err(e) => {
            log::log("ERROR", &e.to_string());
            None
        }
    };
    let mut msg = MSG::default();
    // SAFETY: standard message loop; `msg` is a valid out pointer. Returns 0 on WM_QUIT, -1 on error.
    while unsafe { GetMessageW(&mut msg, None, 0, 0) }.0 > 0 {
        // SAFETY: `msg` was filled by GetMessageW.
        unsafe { DispatchMessageW(&msg) };
    }
    Ok(())
}

fn main() {
    log::install_panic_hook();
    log::log("INFO", "start");
    if let Err(e) = run() {
        log::log("ERROR", &e.to_string());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn name(test: &str) -> String {
        format!(r"Local\traypulse-test-{}-{test}", std::process::id())
    }

    #[test]
    fn fr_1_1_second_acquire_reports_existing() {
        let n = name("second");
        let first = SingleInstance::acquire(&n).expect("acquire");
        assert!(first.is_some());
        assert!(SingleInstance::acquire(&n).expect("acquire").is_none());
    }

    #[test]
    fn fr_14_ac3_iss_matches_mutex_and_window_class() {
        let iss = include_str!("../installer/traypulse.iss");
        // SAFETY: WINDOW_CLASS is a static NUL-terminated wide string.
        let class = unsafe { WINDOW_CLASS.to_string() }.expect("utf16");
        assert!(iss.contains(SINGLE_INSTANCE_NAME));
        assert!(iss.contains(&class));
    }

    #[test]
    fn fr_1_1_mutex_name_has_backslash_and_no_tab() {
        assert!(SINGLE_INSTANCE_NAME.contains('\\') && !SINGLE_INSTANCE_NAME.contains('\t'));
    }

    #[test]
    fn fr_1_1_mutex_released_on_drop() {
        let n = name("drop");
        drop(SingleInstance::acquire(&n).expect("acquire"));
        assert!(SingleInstance::acquire(&n).expect("acquire").is_some());
    }
}
