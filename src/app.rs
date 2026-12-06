//! Application state and message classification (pure, testable without a window).

use crate::config::{self, Config, IconStyle, Icons};
use crate::error::Error;
use crate::render::{self, OwnedBitmap, OwnedIcon};
use crate::sources::gpu::Gpu;
use crate::sources::mouse::{self, Update};
use crate::sources::timer::{self, Mode, Timer};
use crate::sources::{cpu, mem};
use crate::tray::{self, Mark, MenuEntry, WM_TRAY};
use crate::{grids, log, logo, text, theme};
use std::path::PathBuf;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::Graphics::Gdi::HBITMAP;
use windows::Win32::UI::HiDpi::{GetDpiForSystem, GetSystemMetricsForDpi};
use windows::Win32::UI::Shell::{NIN_SELECT, NINF_KEY};
use windows::Win32::UI::WindowsAndMessaging::{
    SM_CXSMICON, WM_APP, WM_COMMAND, WM_CONTEXTMENU, WM_DISPLAYCHANGE, WM_SETTINGCHANGE, WM_TIMER,
};

/// Posted by the mouse thread; `wparam` is `mouse::encode`.
pub const WM_APP_MOUSE: u32 = WM_APP + 2;

/// What a window message means for the app.
#[derive(Debug, PartialEq, Eq)]
pub enum Event {
    /// Explorer restarted; every icon must be added again.
    TaskbarCreated,
    /// Right click on a tray icon; screen coordinates of the anchor.
    ShowMenu {
        x: i32,
        y: i32,
    },
    Command(MenuCommand),
    /// Display or system setting changed; icon size or theme colour may differ.
    StyleChanged,
    /// The poll timer fired: sample CPU and RAM.
    Tick,
    /// Left click or keyboard select on the timer icon: start or pause.
    TimerToggle,
    /// The mouse thread reported a state.
    Mouse(Update),
}

/// `NIN_SELECT | NINF_KEY` = 0x401 per shellapi.h. `NINF_KEY` and `NIN_SELECT` are in the `windows`
/// crate; `NIN_KEYSELECT` itself is not, and the value is not on learn.microsoft.com: check by hand.
const NIN_KEYSELECT: u32 = NIN_SELECT | NINF_KEY;

/// Id of the poll timer on the hidden window.
pub const POLL_TIMER_ID: usize = 1;
/// Id of the one-shot timer set for the exact end of a countdown.
pub const END_TIMER_ID: usize = 2;
/// First id of the countdown items: `COUNTDOWN_BASE + index into config.timer_minutes`.
const COUNTDOWN_BASE: u16 = 100;

/// Items of the context menu; ids are the `WM_COMMAND` identifiers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuCommand {
    Exit,
    /// Shows or hides one icon (menu check item).
    Toggle(Metric),
    ToggleAutostart,
    /// Radio items of «Вид».
    Shapes,
    Digits,
    About,
    Stopwatch,
    Reset,
    /// Index into `config.timer_minutes`.
    Countdown(u8),
}

impl MenuCommand {
    const FIXED: [MenuCommand; 12] = [
        MenuCommand::Shapes,
        MenuCommand::Digits,
        MenuCommand::About,
        MenuCommand::Exit,
        MenuCommand::Toggle(Metric::Cpu),
        MenuCommand::Toggle(Metric::Ram),
        MenuCommand::Toggle(Metric::Gpu),
        MenuCommand::Toggle(Metric::Mouse),
        MenuCommand::Toggle(Metric::Timer),
        MenuCommand::Stopwatch,
        MenuCommand::Reset,
        MenuCommand::ToggleAutostart,
    ];

    pub const fn id(self) -> u16 {
        match self {
            MenuCommand::Exit => 1,
            MenuCommand::Toggle(Metric::Cpu) => 2,
            MenuCommand::Toggle(Metric::Ram) => 3,
            MenuCommand::Toggle(Metric::Gpu) => 9,
            MenuCommand::Toggle(Metric::Mouse) => 10,
            MenuCommand::Toggle(Metric::Timer) => 11,
            MenuCommand::Stopwatch => 4,
            MenuCommand::Reset => 5,
            MenuCommand::ToggleAutostart => 6,
            MenuCommand::Shapes => 7,
            MenuCommand::Digits => 8,
            MenuCommand::About => 12,
            MenuCommand::Countdown(i) => COUNTDOWN_BASE + i as u16,
        }
    }

    pub fn from_id(id: u16) -> Option<MenuCommand> {
        if let Some(index) = id.checked_sub(COUNTDOWN_BASE) {
            return (usize::from(index) < config::MAX_TIMERS)
                .then_some(MenuCommand::Countdown(index as u8));
        }
        Self::FIXED.into_iter().find(|c| c.id() == id)
    }
}

/// Which menu picture an entry asks for (FR-13 AC3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuArt {
    Cpu,
    Ram,
    Gpu,
    Mouse,
    Timer,
    Logo,
}

impl MenuArt {
    pub const ALL: [MenuArt; 6] = [
        MenuArt::Cpu,
        MenuArt::Ram,
        MenuArt::Gpu,
        MenuArt::Mouse,
        MenuArt::Timer,
        MenuArt::Logo,
    ];
}

/// Menu bitmaps for one size and colour table (FR-13 AC3); a menu does not own them, so they
/// stay here until the key changes and are freed on drop.
pub struct MenuIcons {
    made_for: (i32, theme::GridColors),
    /// Indexed by `MenuArt as usize`; `None` = that entry shows text only.
    bitmaps: [Option<OwnedBitmap>; 6],
}

impl MenuIcons {
    /// Neutral look: grids at level 100 in `Tone::Ok`, the timer Flat in `Tone::Timer`, the logo.
    /// Any failure leaves its slot `None`; one ERROR is logged per build.
    fn build(
        size: i32,
        colors: theme::GridColors,
        grids: &grids::Grids,
        logo: Option<&logo::Mark>,
    ) -> MenuIcons {
        let t = u32::try_from(size).unwrap_or(0);
        let mut failed = None;
        let mut bitmap = |px: Option<Vec<u32>>| {
            let r = px
                .ok_or(Error::Icon(text::ICON_TOO_SMALL))
                .and_then(|p| Ok(render::bitmap_from_pixels(&p, size)?));
            r.map_err(|e| failed.get_or_insert(e)).ok()
        };
        let mut grid = |icon: grids::Icon, flat_timer: bool| {
            let tone = if flat_timer {
                theme::Tone::Timer
            } else {
                theme::Tone::Ok
            };
            bitmap(grids::render(
                grids,
                icon,
                t,
                100,
                &colors.paint(tone, flat_timer),
            ))
        };
        let bitmaps = [
            grid(grids::Icon::Cpu, false),
            grid(grids::Icon::Ram, false),
            grid(grids::Icon::Gpu, false),
            grid(grids::Icon::Mouse, false),
            grid(grids::Icon::Timer, true),
            logo.and_then(|m| bitmap(logo::render(m, t))),
        ];
        if let Some(e) = failed {
            log::log("ERROR", &format!("menu icons: {e}"));
        }
        MenuIcons {
            made_for: (size, colors),
            bitmaps,
        }
    }

    pub fn handle(&self, art: MenuArt) -> Option<HBITMAP> {
        self.bitmaps[art as usize].as_ref().map(OwnedBitmap::handle)
    }
}

/// The grouped context menu of FR-13 AC1. `icons` is what the user wants shown (check state),
/// `art` gives a bitmap per entry; `None` leaves the entry without a picture, never without text.
pub fn menu(
    icons: Icons,
    minutes: &[u32],
    autostart: bool,
    style: IconStyle,
    art: impl Fn(MenuArt) -> Option<HBITMAP>,
) -> Vec<MenuEntry> {
    let item = |c: MenuCommand, text: &str, mark: Mark, a: Option<MenuArt>| MenuEntry::Item {
        id: c.id(),
        text: text.into(),
        mark,
        bitmap: a.and_then(&art),
    };
    let check = |m: Metric, text: &str, on: bool, a: MenuArt| {
        item(MenuCommand::Toggle(m), text, Mark::Check(on), Some(a))
    };
    let mut timer = Vec::new();
    for (i, m) in minutes.iter().enumerate() {
        let c = MenuCommand::Countdown(i as u8);
        timer.push(item(c, &text::timer_item(*m), Mark::None, None));
    }
    timer.push(item(
        MenuCommand::Stopwatch,
        text::MENU_STOPWATCH,
        Mark::None,
        None,
    ));
    timer.push(item(MenuCommand::Reset, text::MENU_RESET, Mark::None, None));
    vec![
        MenuEntry::Submenu {
            text: text::MENU_ICONS.into(),
            bitmap: art(MenuArt::Cpu),
            items: vec![
                check(Metric::Cpu, text::MENU_CPU, icons.cpu, MenuArt::Cpu),
                check(Metric::Ram, text::MENU_RAM, icons.ram, MenuArt::Ram),
                check(Metric::Gpu, text::MENU_GPU, icons.gpu, MenuArt::Gpu),
                check(Metric::Mouse, text::MENU_MOUSE, icons.mouse, MenuArt::Mouse),
                check(Metric::Timer, text::MENU_TIMER, icons.timer, MenuArt::Timer),
            ],
        },
        MenuEntry::Submenu {
            text: text::MENU_VIEW.into(),
            bitmap: None,
            items: vec![
                item(
                    MenuCommand::Shapes,
                    text::MENU_SHAPES,
                    Mark::Radio(style == IconStyle::Shapes),
                    None,
                ),
                item(
                    MenuCommand::Digits,
                    text::MENU_DIGITS,
                    Mark::Radio(style == IconStyle::Digits),
                    None,
                ),
            ],
        },
        MenuEntry::Submenu {
            text: text::MENU_TIMER.into(),
            bitmap: art(MenuArt::Timer),
            items: timer,
        },
        MenuEntry::Separator,
        item(
            MenuCommand::ToggleAutostart,
            text::MENU_AUTOSTART,
            Mark::Check(autostart),
            None,
        ),
        item(
            MenuCommand::About,
            text::MENU_ABOUT,
            Mark::None,
            Some(MenuArt::Logo),
        ),
        item(MenuCommand::Exit, text::MENU_EXIT, Mark::None, None),
    ]
}

/// Maps a window message to an app event; `None` means "not ours".
pub fn classify(msg: u32, wparam: WPARAM, lparam: LPARAM, taskbar_created: u32) -> Option<Event> {
    // A registered id is never 0, so an unset id cannot match by accident.
    if taskbar_created != 0 && msg == taskbar_created {
        return Some(Event::TaskbarCreated);
    }
    match msg {
        // Version 4: event in LOWORD(lparam); anchor in wparam (x low word, y high word, signed).
        WM_TRAY if (lparam.0 as u32 & 0xFFFF) == WM_CONTEXTMENU => Some(Event::ShowMenu {
            x: (wparam.0 & 0xFFFF) as u16 as i16 as i32,
            y: ((wparam.0 >> 16) & 0xFFFF) as u16 as i16 as i32,
        }),
        // Left click / keyboard select; the icon id is HIWORD(lparam). Other icons: not ours.
        WM_TRAY
            if matches!(lparam.0 as u32 & 0xFFFF, NIN_SELECT | NIN_KEYSELECT)
                && (lparam.0 as u32 >> 16) == Metric::Timer.id() =>
        {
            Some(Event::TimerToggle)
        }
        WM_APP_MOUSE => mouse::decode(wparam.0).map(Event::Mouse),
        // Any setting change (incl. ImmersiveColorSet) re-reads the style; see docs/decisions.md.
        WM_DISPLAYCHANGE | WM_SETTINGCHANGE => Some(Event::StyleChanged),
        WM_TIMER if wparam.0 == POLL_TIMER_ID || wparam.0 == END_TIMER_ID => Some(Event::Tick),
        WM_COMMAND => MenuCommand::from_id((wparam.0 & 0xFFFF) as u16).map(Event::Command),
        _ => None,
    }
}

/// How icons are drawn: pixel size, digit colours (0xRRGGBB) and grid colours.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Style {
    pub size: i32,
    pub color: u32,
    /// Colour (0xRRGGBB) of a charging slot's digits.
    pub charge_color: u32,
    pub icon_style: IconStyle,
    pub colors: theme::GridColors,
}

/// What a shape icon shows: fill level (0-100), status colour class, mouse on the dock.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Look {
    pub level: u8,
    pub tone: theme::Tone,
    pub charging: bool,
}

/// Grid of a slot; a charging mouse has its own art.
fn icon(m: Metric, charging: bool) -> grids::Icon {
    match m {
        Metric::Cpu => grids::Icon::Cpu,
        Metric::Ram => grids::Icon::Ram,
        Metric::Timer => grids::Icon::Timer,
        Metric::Gpu => grids::Icon::Gpu,
        Metric::Mouse if charging => grids::Icon::MouseCharging,
        Metric::Mouse => grids::Icon::Mouse,
    }
}

/// Draws a slot: digits from `text`, or the pixel grid from `look`. The timer is Flat, the
/// others Shaded.
fn draw(
    metric: Metric,
    text: &str,
    look: Look,
    style: Style,
    grids: &grids::Grids,
) -> Result<OwnedIcon, Error> {
    match style.icon_style {
        IconStyle::Digits => Ok(render::icon(text, style.size, style.digit_color(look))?),
        IconStyle::Shapes => {
            // A negative size becomes 0, which `render` refuses like any size below 16.
            let size = u32::try_from(style.size).unwrap_or(0);
            let paint = style.colors.paint(look.tone, metric == Metric::Timer);
            let px = grids::render(grids, icon(metric, look.charging), size, look.level, &paint)
                .ok_or(Error::Icon(text::ICON_TOO_SMALL))?;
            Ok(render::icon_from_pixels(&px, style.size)?)
        }
    }
}

impl Style {
    /// Digit colour of a slot (FR-11): charging green, then the status fill `n` of the shape
    /// tone; no value, `Ok` and the timer keep the theme colour.
    fn digit_color(self, look: Look) -> u32 {
        match look.tone {
            _ if look.charging => self.charge_color,
            // Fill rows Ok/Warn/Crit, column 0 = the status fill `n`.
            theme::Tone::Crit => self.colors.fill[2][0],
            theme::Tone::Warn => self.colors.fill[1][0],
            theme::Tone::None | theme::Tone::Ok | theme::Tone::Timer => self.color,
        }
    }
}

/// Used when the system reports a non-positive small-icon size.
const FALLBACK_ICON_SIZE: i32 = 16;

/// Small-icon size at the system DPI (per spec) and the colour for the current theme.
pub fn current_style(config: &Config) -> Style {
    // SAFETY: plain queries without arguments or pointers.
    let size = unsafe { GetSystemMetricsForDpi(SM_CXSMICON, GetDpiForSystem()) };
    let light = theme::read_light_theme();
    Style {
        size: if size > 0 { size } else { FALLBACK_ICON_SIZE },
        color: theme::text_color(light),
        charge_color: theme::charge_color(light),
        icon_style: config.icon_style,
        colors: theme::grid_colors(light, &config.colors.dark, &config.colors.light),
    }
}

/// Calls `apply` with `new` first and drops the old icon only afterwards (FR-2 AC6). An `apply`
/// error is logged and `new` is kept anyway: `TaskbarCreated` adds it again.
pub fn replace_icon(
    slot: &mut OwnedIcon,
    new: OwnedIcon,
    apply: impl FnOnce(&OwnedIcon) -> Result<(), Error>,
) {
    if let Err(e) = apply(&new) {
        log::log("ERROR", &e.to_string());
    }
    *slot = new; // drops the old icon
}

fn log_read_error(e: &Error) {
    log::log("ERROR", &e.to_string());
}

/// Ok value, or `None` after logging the error if the previous read did not fail already.
fn note<T>(failed: &mut bool, r: Result<T, Error>, mut log_error: impl FnMut(&Error)) -> Option<T> {
    match r {
        Ok(v) => {
            *failed = false;
            Some(v)
        }
        Err(e) => {
            if !*failed {
                log_error(&e);
            }
            *failed = true;
            None
        }
    }
}

/// What the tray must do after `State::toggle`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    Add,
    Delete,
    /// Only the config changed: the source is not available, so no icon is shown or removed.
    Quiet,
}

/// Which tray icon a value belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Metric {
    Cpu,
    Ram,
    Timer,
    /// Appended last so the timer keeps id 3 (pinned icons are identified by `uID`).
    Gpu,
    /// Appended after the GPU, id 5.
    Mouse,
}

impl Metric {
    pub const ALL: [Metric; 5] = [
        Metric::Cpu,
        Metric::Ram,
        Metric::Timer,
        Metric::Gpu,
        Metric::Mouse,
    ];

    /// `uID` of the tray icon (FR-1.2: one per metric); never 0.
    pub const fn id(self) -> u32 {
        self as u32 + 1
    }
}

/// One tray icon: what is drawn and shown now.
pub struct Slot {
    pub id: u32,
    pub icon: OwnedIcon,
    pub text: String,
    pub tip: String,
    pub visible: bool,
    pub look: Look,
}

/// State reachable from the window procedure; `slots` is indexed by `Metric as usize`.
pub struct State {
    pub slots: [Slot; 5],
    pub style: Style,
    /// Parsed once from the shipped art file.
    grids: grids::Grids,
    cpu: cpu::Cpu,
    timer: Timer,
    /// `None` when no GPU adapter reports a temperature; the GPU slot then stays hidden (FR-6 AC1).
    gpu: Option<Gpu>,
    /// Last read of each source failed; logged only on the ok-to-error transition.
    cpu_failed: bool,
    mem_failed: bool,
    /// A non-`Absent` mouse update arrived: the dongle exists, so the mouse icon can be shown.
    mouse_seen: bool,
    /// First logo mark of the shipped art; `None` when the file does not parse (logged once).
    logo: Option<logo::Mark>,
    /// Built on the first menu, rebuilt when the size or the light colours change.
    menu_icons: Option<MenuIcons>,
    pub config: Config,
    /// Where `save_config` writes; `None` when `APPDATA` is unset.
    pub config_path: Option<PathBuf>,
}

impl State {
    pub fn new(config: Config) -> Result<State, Error> {
        let style = current_style(&config);
        let grids = grids::parse(grids::PRO)?;
        let logo = match logo::parse(logo::LOGO) {
            Ok(marks) => marks.into_iter().next(),
            Err(e) => {
                log::log("ERROR", &format!("logo: {e}"));
                None
            }
        };
        let shown = render::format_value(None);
        let icons = config.icons;
        let slot = |m: Metric, shown: String, tip: String| -> Result<Slot, Error> {
            Ok(Slot {
                id: m.id(),
                icon: draw(m, &shown, Look::default(), style, &grids)?,
                text: shown,
                tip,
                visible: true,
                look: Look::default(),
            })
        };
        Ok(State {
            slots: [
                Slot {
                    visible: icons.cpu,
                    ..slot(Metric::Cpu, shown.clone(), text::cpu_tip(None))?
                },
                Slot {
                    visible: icons.ram,
                    ..slot(Metric::Ram, shown, text::ram_tip(None, 0, 0))?
                },
                Slot {
                    visible: icons.timer,
                    ..slot(
                        Metric::Timer,
                        render::format_value(Some(0)),
                        text::timer_tip(true, false, "0:00"),
                    )?
                },
                Slot {
                    visible: false,
                    ..slot(Metric::Gpu, render::format_value(None), text::gpu_tip(None))?
                },
                Slot {
                    visible: false,
                    ..slot(
                        Metric::Mouse,
                        render::format_value(None),
                        text::mouse_tip(None),
                    )?
                },
            ],
            style,
            grids,
            cpu: cpu::Cpu::default(),
            timer: Timer::new(Mode::Stopwatch),
            gpu: None,
            cpu_failed: false,
            mem_failed: false,
            mouse_seen: false,
            logo,
            menu_icons: None,
            config,
            config_path: None,
        })
    }

    /// Menu bitmaps for the current size, always in the light colours: the standard menu is light
    /// in both Windows themes (Q-M2).
    pub fn menu_icons(&mut self) -> &MenuIcons {
        let colors =
            theme::grid_colors(Some(1), &self.config.colors.dark, &self.config.colors.light);
        let wanted = (self.style.size, colors);
        let fresh = match self.menu_icons.take() {
            Some(m) if m.made_for == wanted => m,
            // The old bitmaps are deleted here, after the new ones are made.
            old => {
                let new = MenuIcons::build(wanted.0, colors, &self.grids, self.logo.as_ref());
                drop(old);
                new
            }
        };
        self.menu_icons.insert(fresh)
    }

    /// Enables the GPU source; its icon is shown unless the user hid it.
    pub fn set_gpu(&mut self, gpu: Gpu) {
        self.gpu = Some(gpu);
        self.slots[Metric::Gpu as usize].visible = self.config.icons.gpu;
    }

    /// Polls the GPU (paced by `Gpu`) and shows the value; no-op without a GPU source.
    pub fn gpu_to(
        &mut self,
        now: Instant,
        apply: impl FnMut(u32, &OwnedIcon, &str) -> Result<(), Error>,
    ) {
        let Some(v) = self.gpu.as_mut().and_then(|g| g.poll(now, log_read_error)) else {
            return;
        };
        let look = self.look_for(Metric::Gpu, v, false);
        if let Err(e) = self.update_look_to(
            Metric::Gpu,
            render::format_value(v),
            text::gpu_tip(v),
            look,
            apply,
        ) {
            log::log("ERROR", &e.to_string());
        }
    }

    /// Shows a mouse update. `Absent` changes nothing. The icon stays hidden until the first
    /// other update (`Lost` included: the dongle exists, docs/decisions.md); returns `true` when
    /// the slot has just become visible and the caller must add the tray icon.
    pub fn mouse_to(
        &mut self,
        u: Update,
        apply: impl FnMut(u32, &OwnedIcon, &str) -> Result<(), Error>,
    ) -> bool {
        let st = match u {
            Update::Absent => return false,
            Update::Lost => None,
            Update::State(s) => Some(s),
        };
        // Asleep or lost: a dash in the normal colour, even on the dock.
        let awake = st.filter(|s| s.connected);
        let value = awake.map(|s| u32::from(s.percent));
        let charging = awake.is_some_and(|s| s.charging);
        let look = self.look_for(Metric::Mouse, value, charging);
        self.mouse_seen = true;
        let was_visible = self.slots[Metric::Mouse as usize].visible;
        let r = self.update_look_to(
            Metric::Mouse,
            render::format_value(value),
            text::mouse_tip(st),
            look,
            apply,
        );
        if let Err(e) = r {
            log::log("ERROR", &e.to_string());
            return false;
        }
        if !self.config.icons.mouse {
            return false;
        }
        self.slots[Metric::Mouse as usize].visible = true;
        !was_visible
    }

    /// Fill level and tone of a metric's value from the config thresholds; `charging` only
    /// matters for the mouse. No value: level 0, no tone.
    pub fn look_for(&self, metric: Metric, value: Option<u32>, charging: bool) -> Look {
        let c = &self.config;
        let (level, tone) = match metric {
            Metric::Cpu => (
                theme::percent_level(value),
                theme::rising(value, c.cpu_warn, c.cpu_crit),
            ),
            Metric::Ram => (
                theme::percent_level(value),
                theme::rising(value, c.ram_warn, c.ram_crit),
            ),
            Metric::Gpu => (
                theme::gpu_level(value, c.gpu_scale_min, c.gpu_scale_max),
                theme::rising(value, c.gpu_warn, c.gpu_crit),
            ),
            Metric::Mouse => (
                theme::percent_level(value),
                theme::falling(value, c.mouse_warn, c.mouse_low, charging),
            ),
            Metric::Timer => return Look::default(), // needs the time: `timer_look`
        };
        Look {
            level,
            tone,
            charging: charging && value.is_some(),
        }
    }

    /// Ring level and the timer tone for the timer icon at `now`.
    fn timer_look(&self, now: Instant) -> Look {
        let ring = Duration::from_secs(u64::from(self.config.stopwatch_ring_min) * 60);
        Look {
            level: timer::ring_level(&self.timer, now, ring),
            tone: theme::Tone::Timer,
            charging: false,
        }
    }

    /// Whether the metric's source can currently supply a value.
    fn available(&self, metric: Metric) -> bool {
        match metric {
            Metric::Gpu => self.gpu.is_some(),
            Metric::Mouse => self.mouse_seen,
            Metric::Cpu | Metric::Ram | Metric::Timer => true,
        }
    }

    /// Flips the user's wish for the metric's icon (`config.icons`) and says what the tray must
    /// do. `None` if refused: the last shown icon stays (Q1), otherwise there would be no menu
    /// left to exit from.
    pub fn toggle(&mut self, metric: Metric) -> Option<Change> {
        let shown = self.slots.iter().filter(|s| s.visible).count();
        let visible = self.slots[metric as usize].visible;
        if visible && shown == 1 {
            return None;
        }
        let want = !self.wanted(metric);
        self.set_wanted(metric, want);
        if want && self.available(metric) && !visible {
            self.slots[metric as usize].visible = true;
            Some(Change::Add)
        } else if !want && visible {
            self.slots[metric as usize].visible = false;
            Some(Change::Delete)
        } else {
            Some(Change::Quiet)
        }
    }

    fn wanted(&self, metric: Metric) -> bool {
        let i = &self.config.icons;
        match metric {
            Metric::Cpu => i.cpu,
            Metric::Ram => i.ram,
            Metric::Timer => i.timer,
            Metric::Gpu => i.gpu,
            Metric::Mouse => i.mouse,
        }
    }

    fn set_wanted(&mut self, metric: Metric, on: bool) {
        let i = &mut self.config.icons;
        match metric {
            Metric::Cpu => i.cpu = on,
            Metric::Ram => i.ram = on,
            Metric::Timer => i.timer = on,
            Metric::Gpu => i.gpu = on,
            Metric::Mouse => i.mouse = on,
        }
    }

    /// Sets the slot's visibility and mirrors it into the config.
    pub fn set_visible(&mut self, metric: Metric, visible: bool) {
        self.slots[metric as usize].visible = visible;
        self.set_wanted(metric, visible);
    }

    /// Saves the config to `config_path`; an error is logged, never shown.
    pub fn save_config(&self) {
        let Some(p) = &self.config_path else { return };
        if let Err(e) = config::save(p, &self.config) {
            log::log("ERROR", &format!("cannot save settings: {e}"));
        }
    }

    /// Samples CPU and RAM and updates both icons. A failed read shows «–» and is logged once.
    pub fn tick(&mut self, hwnd: HWND) {
        let value = note(&mut self.cpu_failed, cpu::read(), log_read_error)
            .and_then(|t| self.cpu.sample(t));
        self.report(hwnd, Metric::Cpu, value, text::cpu_tip(value));

        let mem = note(&mut self.mem_failed, mem::read(), log_read_error);
        let tip = text::ram_tip(
            mem.map(|m| m.load),
            mem.map_or(0, |m| mem::tenths_of_gb(m.used())),
            mem.map_or(0, |m| mem::tenths_of_gb(m.total)),
        );
        self.report(hwnd, Metric::Ram, mem.map(|m| m.load), tip);

        self.gpu_to(Instant::now(), |id, icon, tip| {
            tray::modify(hwnd, id, icon, tip)
        });
        self.refresh_timer(hwnd);
    }

    /// Applies a timer menu command: a mode item replaces the timer and starts it at once (Q1 e).
    pub fn timer_command(&mut self, c: MenuCommand, now: Instant) {
        let mode = match c {
            MenuCommand::Stopwatch => Mode::Stopwatch,
            MenuCommand::Countdown(i) => match self.config.timer_minutes.get(usize::from(i)) {
                Some(m) => Mode::Countdown(Duration::from_secs(u64::from(*m) * 60)),
                None => return,
            },
            MenuCommand::Reset => {
                self.timer.reset(now);
                return;
            }
            _ => return,
        };
        self.timer = Timer::new(mode);
        self.timer.toggle(now);
    }

    /// `timer_to` now, applied to the real tray icon; notifies once when a countdown ends. A
    /// failed notification is logged, not retried.
    pub fn refresh_timer(&mut self, hwnd: HWND) {
        let finished = self.timer_to(Instant::now(), |id, icon, tip| {
            tray::modify(hwnd, id, icon, tip)
        });
        if finished
            && let Err(e) = tray::notify(
                hwnd,
                self.notify_id(),
                text::NOTIFY_TITLE,
                &self.finished_body(),
            )
        {
            log::log("ERROR", &e.to_string());
        }
    }

    /// Icon that carries the countdown notification: the timer's, or the first shown one when the
    /// timer icon is hidden (Q-M4).
    pub fn notify_id(&self) -> u32 {
        let timer = &self.slots[Metric::Timer as usize];
        if timer.visible {
            return timer.id;
        }
        self.slots
            .iter()
            .find(|s| s.visible)
            .map_or(timer.id, |s| s.id)
    }

    /// Delay for the one-shot end timer, see `timer::end_delay_ms`.
    pub fn end_delay(&self, now: Instant) -> Option<u32> {
        timer::end_delay_ms(&self.timer, now)
    }

    /// Notification text for the countdown that just ended.
    fn finished_body(&self) -> String {
        let minutes = match self.timer.mode() {
            Mode::Countdown(d) => d.as_secs() / 60,
            Mode::Stopwatch => 0,
        };
        text::notify_body(u32::try_from(minutes).unwrap_or(u32::MAX))
    }

    /// Starts or pauses the timer (the field stays private to this module).
    pub fn toggle_timer(&mut self, now: Instant) {
        self.timer.toggle(now);
    }

    /// Polls the timer and shows its value on the third icon. Returns `true` once when a
    /// countdown has just finished, even if showing the value failed (that error is logged).
    pub fn timer_to(
        &mut self,
        now: Instant,
        apply: impl FnMut(u32, &OwnedIcon, &str) -> Result<(), Error>,
    ) -> bool {
        let finished = self.timer.poll(now);
        let text = render::format_value(Some(timer::icon_value(&self.timer, now)));
        let (stopwatch, shown) = match self.timer.mode() {
            Mode::Stopwatch => (true, timer::clock(self.timer.elapsed(now), false)),
            Mode::Countdown(_) => (
                false,
                timer::clock(self.timer.remaining(now).unwrap_or_default(), true),
            ),
        };
        let tip = text::timer_tip(stopwatch, self.timer.is_paused(), &shown);
        let look = self.timer_look(now);
        if let Err(e) = self.update_look_to(Metric::Timer, text, tip, look, apply) {
            log::log("ERROR", &e.to_string());
        }
        finished
    }

    fn report(&mut self, hwnd: HWND, metric: Metric, value: Option<u32>, tip: String) {
        let look = self.look_for(metric, value, false);
        let r = self.update_look_to(
            metric,
            render::format_value(value),
            tip,
            look,
            |id, i, t| tray::modify(hwnd, id, i, t),
        );
        if let Err(e) = r {
            log::log("ERROR", &e.to_string());
        }
    }

    /// Icons for every slot's own text and look in `style`; all or nothing.
    fn render_all(&self, style: Style) -> Result<Vec<OwnedIcon>, Error> {
        (Metric::ALL.into_iter().zip(&self.slots))
            .map(|(m, s)| draw(m, &s.text, s.look, style, &self.grids))
            .collect()
    }

    /// Re-reads the style and redraws visible icons in place (`NIM_MODIFY`) only if it changed.
    pub fn restyle(&mut self, hwnd: HWND) -> Result<(), Error> {
        self.restyle_to(current_style(&self.config), |id, icon, tip| {
            tray::modify(hwnd, id, icon, tip)
        })
    }

    /// Switches to `style`; does nothing (no `apply`, same icons) if it equals the current one.
    /// `apply` is called for visible slots only.
    pub fn restyle_to(
        &mut self,
        style: Style,
        mut apply: impl FnMut(u32, &OwnedIcon, &str) -> Result<(), Error>,
    ) -> Result<(), Error> {
        if style == self.style {
            return Ok(());
        }
        let icons = self.render_all(style)?;
        self.style = style;
        for (slot, new) in self.slots.iter_mut().zip(icons) {
            if slot.visible {
                let id = slot.id;
                replace_icon(&mut slot.icon, new, |i| apply(id, i, &slot.tip));
            } else {
                slot.icon = new;
            }
        }
        Ok(())
    }

    /// Switches between shapes and digits: visible icons are redrawn once, nothing happens if
    /// `s` is already active. The config follows only after the redraw succeeded.
    pub fn set_icon_style(
        &mut self,
        s: IconStyle,
        apply: impl FnMut(u32, &OwnedIcon, &str) -> Result<(), Error>,
    ) -> Result<(), Error> {
        self.restyle_to(
            Style {
                icon_style: s,
                ..self.style
            },
            apply,
        )?;
        self.config.icon_style = s;
        Ok(())
    }

    /// Shows `text` and `tip` on the metric's icon. No redraw if the text is unchanged, no
    /// `apply` if nothing changed; a hidden slot only stores the values.
    #[cfg(test)]
    pub fn update_to(
        &mut self,
        metric: Metric,
        text: String,
        tip: String,
        apply: impl FnMut(u32, &OwnedIcon, &str) -> Result<(), Error>,
    ) -> Result<(), Error> {
        self.update_look_to(metric, text, tip, Look::default(), apply)
    }

    /// Like `update_to` with a `look`. Digits redraw when the text or the digit colour changes; shapes
    /// when `grids::step`, the tone or `charging` changes. The new text and look are stored
    /// either way.
    pub fn update_look_to(
        &mut self,
        metric: Metric,
        text: String,
        tip: String,
        look: Look,
        mut apply: impl FnMut(u32, &OwnedIcon, &str) -> Result<(), Error>,
    ) -> Result<(), Error> {
        let style = self.style;
        let slot = &mut self.slots[metric as usize];
        let redraw = match style.icon_style {
            IconStyle::Digits => {
                slot.text != text || style.digit_color(slot.look) != style.digit_color(look)
            }
            IconStyle::Shapes => {
                let size = u32::try_from(style.size).unwrap_or(0);
                let grid =
                    grids::fit(size).and_then(|f| self.grids.get(icon(metric, look.charging), f.s));
                let step = |l: Look| grid.map(|g| grids::step(g, metric == Metric::Timer, l.level));
                step(slot.look) != step(look)
                    || slot.look.tone != look.tone
                    || slot.look.charging != look.charging
            }
        };
        if !redraw {
            slot.text = text;
            slot.look = look;
            if slot.tip != tip {
                slot.tip = tip;
                // Returned, not logged like in replace_icon: no icon to keep, the next tick retries.
                if slot.visible {
                    apply(slot.id, &slot.icon, &slot.tip)?;
                }
            }
            return Ok(());
        }
        let new = draw(metric, &text, look, style, &self.grids)?;
        slot.text = text;
        slot.look = look;
        slot.tip = tip;
        if slot.visible {
            let id = slot.id;
            replace_icon(&mut slot.icon, new, |i| apply(id, i, &slot.tip));
        } else {
            slot.icon = new;
        }
        Ok(())
    }

    /// Explorer restarted: redraw with the current style and add every visible icon again. A
    /// failed redraw keeps the old icons and style; each failed add is logged on its own.
    pub fn readd(&mut self, hwnd: HWND) {
        let style = current_style(&self.config);
        match self.render_all(style) {
            Ok(icons) => {
                self.style = style;
                for (slot, icon) in self.slots.iter_mut().zip(icons) {
                    slot.icon = icon;
                }
            }
            Err(e) => log::log("ERROR", &e.to_string()),
        }
        for slot in self.slots.iter().filter(|s| s.visible) {
            if let Err(e) = tray::add(hwnd, slot.id, &slot.icon, &slot.tip) {
                log::log("ERROR", &e.to_string());
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;
    use windows::Win32::UI::WindowsAndMessaging::WM_PAINT;

    /// Config with digit icons: pixel and redraw tests below are about digits.
    fn digits() -> Config {
        Config {
            icon_style: IconStyle::Digits,
            ..Config::default()
        }
    }

    #[test]
    fn fr_1_2_taskbar_created_message_maps_to_readd() {
        assert_eq!(
            classify(0xC123, WPARAM(0), LPARAM(0), 0xC123),
            Some(Event::TaskbarCreated)
        );
    }

    #[test]
    fn fr_1_3_menu_command_from_id() {
        assert_eq!(
            MenuCommand::from_id(MenuCommand::Exit.id()),
            Some(MenuCommand::Exit)
        );
        assert_eq!(MenuCommand::from_id(999), None);
    }

    #[test]
    fn fr_1_3_context_menu_callback_maps_to_show_menu() {
        // x = 100, y = -5 (negative on a monitor left of the primary), icon id 1 in HIWORD(lparam).
        let wparam = WPARAM(100 | (((-5i16) as u16 as usize) << 16));
        let lparam = LPARAM((1 << 16) | WM_CONTEXTMENU as isize);
        assert_eq!(
            classify(WM_TRAY, wparam, lparam, 0xC123),
            Some(Event::ShowMenu { x: 100, y: -5 })
        );
        // Other tray events (e.g. mouse move) are ignored.
        assert_eq!(classify(WM_TRAY, wparam, LPARAM(0x200), 0xC123), None);
    }

    #[test]
    fn fr_1_3_wm_command_maps_to_exit() {
        let wparam = WPARAM(MenuCommand::Exit.id() as usize);
        assert_eq!(
            classify(WM_COMMAND, wparam, LPARAM(0), 0xC123),
            Some(Event::Command(MenuCommand::Exit))
        );
        assert_eq!(classify(WM_COMMAND, WPARAM(999), LPARAM(0), 0xC123), None);
    }

    #[test]
    fn fr_2_ac5_display_and_setting_change_map_to_style_changed() {
        for msg in [WM_DISPLAYCHANGE, WM_SETTINGCHANGE] {
            assert_eq!(
                classify(msg, WPARAM(0), LPARAM(0), 0xC123),
                Some(Event::StyleChanged)
            );
        }
    }

    #[test]
    fn fr_2_ac6_old_icon_destroyed_after_modify() {
        use windows::Win32::Graphics::Gdi::DeleteObject;
        use windows::Win32::UI::WindowsAndMessaging::{GetIconInfo, ICONINFO};
        let _g = render::gdi_lock();
        let valid = |h| {
            let mut info = ICONINFO::default();
            // SAFETY: GetIconInfo validates the handle; returned bitmaps are freed right here.
            let ok = unsafe { GetIconInfo(h, &mut info) }.is_ok();
            if ok {
                // SAFETY: bitmaps from GetIconInfo belong to the caller.
                unsafe {
                    let _ = DeleteObject(info.hbmMask.into());
                    let _ = DeleteObject(info.hbmColor.into());
                }
            }
            ok
        };
        let mut slot = render::icon("1", 16, 0xFF_FFFF).expect("icon");
        let old = slot.handle();
        let new = render::icon("2", 16, 0xFF_FFFF).expect("icon");
        let new_raw = new.handle();
        replace_icon(&mut slot, new, |n| {
            assert_eq!(n.handle(), new_raw);
            assert!(valid(old), "old icon must still exist during modify");
            Ok(())
        });
        assert!(!valid(old));
        assert!(valid(slot.handle()));
    }

    #[test]
    fn fr_2_ac5_restyle_only_when_style_differs() {
        let _g = render::gdi_lock();
        let mut state = State::new(digits()).expect("state");
        let before: Vec<_> = state.slots.iter().map(|s| s.icon.handle()).collect();
        let same = state.style;
        let mut calls = 0;
        state
            .restyle_to(same, |_, _, _| {
                calls += 1;
                Ok(())
            })
            .expect("restyle");
        assert_eq!(calls, 0);
        for (slot, b) in state.slots.iter().zip(&before) {
            assert_eq!(slot.icon.handle(), *b);
        }
        let other = Style {
            color: same.color ^ 0xFF_FFFF,
            ..same
        };
        state
            .restyle_to(other, |_, _, _| {
                calls += 1;
                Ok(())
            })
            .expect("restyle");
        assert_eq!(calls, 3); // one per visible slot
        assert_eq!(state.style, other);
        for (slot, b) in state.slots.iter().zip(&before) {
            assert_ne!(slot.icon.handle(), *b);
        }
    }

    /// ARGB pixels of an icon's colour bitmap (`size` x `size`).
    fn icon_pixels(icon: &OwnedIcon, size: i32) -> Vec<u32> {
        use windows::Win32::Graphics::Gdi::{DeleteObject, GetBitmapBits};
        use windows::Win32::UI::WindowsAndMessaging::{GetIconInfo, ICONINFO};
        let mut out = vec![0u32; (size * size) as usize];
        let mut info = ICONINFO::default();
        // SAFETY: valid handle; `out` holds size*size u32 = the byte count passed; bitmaps freed here.
        unsafe {
            GetIconInfo(icon.handle(), &mut info).expect("info");
            let n = GetBitmapBits(
                info.hbmColor,
                (out.len() * 4) as i32,
                out.as_mut_ptr().cast(),
            );
            let _ = DeleteObject(info.hbmMask.into());
            let _ = DeleteObject(info.hbmColor.into());
            assert_eq!(n as usize, out.len() * 4);
        }
        out
    }

    #[test]
    fn fr_7_ac6_charging_change_redraws_same_text() {
        let _g = render::gdi_lock();
        let mut state = State::new(digits()).expect("state");
        let (mut redraws, mut applies) = (0, 0);
        for charging in [false, true, true, false] {
            let before = state.slots[Metric::Cpu as usize].icon.handle();
            state
                .update_look_to(
                    Metric::Cpu,
                    "40".into(),
                    "t".into(),
                    Look {
                        charging,
                        ..Look::default()
                    },
                    |_, _, _| {
                        applies += 1;
                        Ok(())
                    },
                )
                .expect("update");
            let slot = &state.slots[Metric::Cpu as usize];
            assert_eq!(slot.look.charging, charging);
            let style = state.style;
            let want = render::pixels(
                "40",
                style.size,
                style.digit_color(Look {
                    charging,
                    ..Look::default()
                }),
            )
            .expect("px");
            assert_eq!(icon_pixels(&slot.icon, style.size), want);
            if slot.icon.handle() != before {
                redraws += 1;
            }
        }
        // first "40" (text change), then charging on and off; the repeated charging call is a no-op
        assert_eq!((redraws, applies), (3, 3));
    }

    #[test]
    fn fr_7_ac6_restyle_keeps_charging_colour() {
        let _g = render::gdi_lock();
        let mut state = State::new(digits()).expect("state");
        state
            .update_look_to(
                Metric::Cpu,
                "40".into(),
                "t".into(),
                Look {
                    charging: true,
                    ..Look::default()
                },
                |_, _, _| Ok(()),
            )
            .expect("update");
        let other = Style {
            charge_color: state.style.charge_color ^ 0xFF_FFFF,
            ..state.style
        };
        let before = state.slots[Metric::Cpu as usize].icon.handle();
        state.restyle_to(other, |_, _, _| Ok(())).expect("restyle");
        let slot = &state.slots[Metric::Cpu as usize];
        assert!(slot.look.charging);
        assert_ne!(slot.icon.handle(), before);
        let want = render::pixels("40", other.size, other.charge_color).expect("px");
        assert_eq!(icon_pixels(&slot.icon, other.size), want);
        let plain = render::pixels("40", other.size, other.color).expect("px");
        assert_ne!(want, plain);
    }

    #[test]
    fn fr_4_ac3_redraw_count_equals_value_changes() {
        let _g = render::gdi_lock();
        for metric in [Metric::Cpu, Metric::Ram] {
            let mut state = State::new(digits()).expect("state");
            let (mut redraws, mut applies) = (0, 0);
            for v in [None, Some(5), Some(5), Some(7), Some(7), None, Some(7)] {
                let tip = match metric {
                    Metric::Cpu => text::cpu_tip(v),
                    _ => text::ram_tip(v, 0, 0),
                };
                let before = state.slots[metric as usize].icon.handle();
                state
                    .update_to(metric, render::format_value(v), tip, |_, _, _| {
                        applies += 1;
                        Ok(())
                    })
                    .expect("update");
                if state.slots[metric as usize].icon.handle() != before {
                    redraws += 1;
                }
            }
            assert_eq!((redraws, applies), (4, 4));
        }
    }

    #[test]
    fn fr_3_ac2_tip_only_change_does_not_redraw() {
        let _g = render::gdi_lock();
        let mut state = State::new(digits()).expect("state");
        let before = state.slots[Metric::Cpu as usize].icon.handle();
        let mut applies = 0;
        let same_text = state.slots[Metric::Cpu as usize].text.clone();
        state
            .update_to(Metric::Cpu, same_text, "other".into(), |_, _, tip| {
                assert_eq!(tip, "other");
                applies += 1;
                Ok(())
            })
            .expect("update");
        assert_eq!(applies, 1);
        assert_eq!(state.slots[Metric::Cpu as usize].icon.handle(), before);
    }

    #[test]
    fn fr_5_ac7_end_timer_maps_to_tick() {
        assert_ne!(POLL_TIMER_ID, END_TIMER_ID);
        assert_eq!(
            classify(WM_TIMER, WPARAM(END_TIMER_ID), LPARAM(0), 0xC123),
            Some(Event::Tick)
        );
    }

    #[test]
    fn fr_3_ac2_timer_message_maps_to_tick() {
        assert_eq!(
            classify(WM_TIMER, WPARAM(POLL_TIMER_ID), LPARAM(0), 0xC123),
            Some(Event::Tick)
        );
        assert_eq!(
            classify(WM_TIMER, WPARAM(END_TIMER_ID + 1), LPARAM(0), 0xC123),
            None
        );
    }

    #[test]
    fn fr_3_ac2_poll_interval_is_one_second() {
        assert_eq!(digits().poll_interval_ms, 1000);
    }

    #[test]
    fn fr_3_ac2_note_logs_only_on_transition() {
        let mut failed = false;
        let mut logged = 0;
        let mut run = |failed: &mut bool, ok: bool| {
            let r = if ok {
                Ok(1)
            } else {
                Err(Error::Windows(windows::core::Error::empty()))
            };
            note(failed, r, |_| logged += 1)
        };
        assert_eq!(run(&mut failed, true), Some(1));
        assert_eq!(run(&mut failed, false), None);
        assert_eq!(run(&mut failed, false), None);
        assert!(failed);
        assert_eq!(run(&mut failed, true), Some(1));
        assert!(!failed);
        assert_eq!(run(&mut failed, false), None);
        assert_eq!(logged, 2);
    }

    #[test]
    fn fr_5_ac4_menu_commands_round_trip() {
        let mut all = vec![
            MenuCommand::Exit,
            MenuCommand::Toggle(Metric::Cpu),
            MenuCommand::Toggle(Metric::Ram),
            MenuCommand::Toggle(Metric::Gpu),
            MenuCommand::Toggle(Metric::Mouse),
            MenuCommand::Toggle(Metric::Timer),
            MenuCommand::Stopwatch,
            MenuCommand::Reset,
            MenuCommand::ToggleAutostart,
            MenuCommand::Shapes,
            MenuCommand::Digits,
            MenuCommand::About,
        ];
        all.extend((0..config::MAX_TIMERS as u8).map(MenuCommand::Countdown));
        for c in &all {
            assert_eq!(MenuCommand::from_id(c.id()), Some(*c));
            assert_eq!(
                classify(WM_COMMAND, WPARAM(c.id() as usize), LPARAM(0), 0xC123),
                Some(Event::Command(*c))
            );
        }
        assert!(all.iter().all(|a| a.id() != 0));
        assert!(
            all.iter()
                .all(|a| all.iter().filter(|b| a.id() == b.id()).count() == 1)
        );
        assert_eq!(
            MenuCommand::from_id(COUNTDOWN_BASE + config::MAX_TIMERS as u16),
            None
        );
        assert_eq!(MenuCommand::from_id(0), None);
    }

    fn it(id: u16, text: &str, mark: Mark) -> MenuEntry {
        MenuEntry::Item {
            id,
            text: text.into(),
            mark,
            bitmap: None,
        }
    }

    fn sub(text: &str, items: Vec<MenuEntry>) -> MenuEntry {
        MenuEntry::Submenu {
            text: text.into(),
            bitmap: None,
            items,
        }
    }

    #[test]
    fn fr_13_ac1_menu_structure_for_default_config() {
        let n = Mark::None;
        let got = menu(Icons::default(), &[3, 90], true, IconStyle::Shapes, |_| {
            None
        });
        let want = vec![
            sub(
                "Значки",
                vec![
                    it(2, "CPU", Mark::Check(true)),
                    it(3, "RAM", Mark::Check(true)),
                    it(9, "GPU", Mark::Check(true)),
                    it(10, "Мышь", Mark::Check(true)),
                    it(11, "Таймер", Mark::Check(true)),
                ],
            ),
            sub(
                "Вид",
                vec![
                    it(7, "Фигуры", Mark::Radio(true)),
                    it(8, "Цифры", Mark::Radio(false)),
                ],
            ),
            sub(
                "Таймер",
                vec![
                    it(100, "3 мин", n),
                    it(101, "90 мин", n),
                    it(4, "Секундомер", n),
                    it(5, "Сброс", n),
                ],
            ),
            MenuEntry::Separator,
            it(6, "Автозапуск", Mark::Check(true)),
            it(12, "О программе", n),
            it(1, "Выход", n),
        ];
        assert_eq!(got, want);
    }

    #[test]
    fn fr_13_ac1_check_and_radio_states_follow_inputs() {
        let icons = Icons {
            cpu: false,
            gpu: false,
            ..Icons::default()
        };
        let got = menu(icons, &[5], false, IconStyle::Digits, |_| None);
        let MenuEntry::Submenu { items, .. } = &got[0] else {
            panic!("icons submenu")
        };
        assert_eq!(items[0], it(2, "CPU", Mark::Check(false)));
        assert_eq!(items[2], it(9, "GPU", Mark::Check(false)));
        assert_eq!(items[3], it(10, "Мышь", Mark::Check(true)));
        let MenuEntry::Submenu { items, .. } = &got[1] else {
            panic!("view submenu")
        };
        assert_eq!(items[0], it(7, "Фигуры", Mark::Radio(false)));
        assert_eq!(items[1], it(8, "Цифры", Mark::Radio(true)));
        assert_eq!(got[4], it(6, "Автозапуск", Mark::Check(false)));
    }

    /// Fake handle value that encodes the art, so the test sees which art each entry asked for.
    fn fake(a: MenuArt) -> Option<HBITMAP> {
        Some(HBITMAP(a as usize as *mut std::ffi::c_void))
    }

    #[test]
    fn fr_13_ac3_art_is_asked_per_entry() {
        let got = menu(Icons::default(), &[3], false, IconStyle::Shapes, fake);
        let art = |e: &MenuEntry| match e {
            MenuEntry::Item { bitmap, .. } | MenuEntry::Submenu { bitmap, .. } => *bitmap,
            MenuEntry::Separator => None,
        };
        let MenuEntry::Submenu { items, .. } = &got[0] else {
            panic!("icons submenu")
        };
        let want = [
            MenuArt::Cpu,
            MenuArt::Ram,
            MenuArt::Gpu,
            MenuArt::Mouse,
            MenuArt::Timer,
        ];
        for (e, a) in items.iter().zip(want) {
            assert_eq!(art(e), fake(a));
        }
        assert_eq!(art(&got[0]), fake(MenuArt::Cpu));
        assert_eq!(art(&got[1]), None);
        assert_eq!(art(&got[2]), fake(MenuArt::Timer));
        assert_eq!(art(&got[5]), fake(MenuArt::Logo));
        assert_eq!(art(&got[6]), None);
        assert_eq!(art(&got[4]), None);
    }

    #[test]
    fn fr_13_ac3_failed_art_never_drops_an_item() {
        let with = menu(Icons::default(), &[3], false, IconStyle::Shapes, fake);
        let without = menu(Icons::default(), &[3], false, IconStyle::Shapes, |_| None);
        let count = |v: &[MenuEntry]| {
            v.iter()
                .map(|e| match e {
                    MenuEntry::Submenu { items, .. } => 1 + items.len(),
                    _ => 1,
                })
                .sum::<usize>()
        };
        assert_eq!(count(&with), count(&without));
    }

    /// `(width, height)` of a bitmap, `None` when the handle is not a live GDI object.
    fn bitmap_size(h: HBITMAP) -> Option<(i32, i32)> {
        use windows::Win32::Graphics::Gdi::{BITMAP, GetObjectW};
        let mut bm = BITMAP::default();
        // SAFETY: the out pointer matches the size passed; a stale handle only makes this fail.
        let n = unsafe {
            GetObjectW(
                h.into(),
                size_of::<BITMAP>() as i32,
                Some((&mut bm as *mut BITMAP).cast()),
            )
        };
        (n > 0).then_some((bm.bmWidth, bm.bmHeight))
    }

    #[test]
    fn fr_13_ac3_cache_builds_six_bitmaps_per_size() {
        let _g = render::gdi_lock();
        let mut state = State::new(Config::default()).expect("state");
        for size in [16, 24, 32] {
            state.style.size = size;
            let icons = state.menu_icons();
            for a in MenuArt::ALL {
                let h = icons.handle(a).expect("bitmap");
                assert_eq!(bitmap_size(h), Some((size, size)), "{a:?} at {size}");
            }
        }
    }

    #[test]
    fn fr_13_ac3_cache_is_reused_and_old_bitmaps_are_deleted_on_resize() {
        let _g = render::gdi_lock();
        let mut state = State::new(Config::default()).expect("state");
        state.style.size = 16;
        let first = MenuArt::ALL.map(|a| state.menu_icons().handle(a));
        assert_eq!(first, MenuArt::ALL.map(|a| state.menu_icons().handle(a)));
        state.style.size = 24;
        let second = MenuArt::ALL.map(|a| state.menu_icons().handle(a));
        for (old, new) in first.into_iter().zip(second) {
            let (old, new) = (old.expect("old"), new.expect("new"));
            assert_ne!(old, new);
            assert_eq!(bitmap_size(old), None);
            assert_eq!(bitmap_size(new), Some((24, 24)));
        }
    }

    #[test]
    fn fr_13_ac3_light_colours_change_rebuilds_the_cache() {
        let _g = render::gdi_lock();
        let mut state = State::new(Config::default()).expect("state");
        let before = state.menu_icons().handle(MenuArt::Cpu);
        state.config.colors.light.ok = Some(0x00AA00);
        assert_ne!(state.menu_icons().handle(MenuArt::Cpu), before);
        // The dark table is not used by the menu: no rebuild.
        let again = state.menu_icons().handle(MenuArt::Cpu);
        state.config.colors.dark.ok = Some(0x00BB00);
        assert_eq!(state.menu_icons().handle(MenuArt::Cpu), again);
    }

    #[test]
    fn fr_13_ac3_too_small_size_leaves_text_only_items() {
        let _g = render::gdi_lock();
        let mut state = State::new(Config::default()).expect("state");
        state.style.size = 8;
        let icons = state.menu_icons();
        assert!(MenuArt::ALL.iter().all(|&a| icons.handle(a).is_none()));
        let with = menu(Icons::default(), &[3], false, IconStyle::Shapes, |a| {
            icons.handle(a)
        });
        let without = menu(Icons::default(), &[3], false, IconStyle::Shapes, |_| None);
        assert_eq!(with, without);
        assert_eq!(with.len(), 7);
    }

    #[test]
    fn fr_13_ac3_cpu_menu_pixels_are_the_premultiplied_grid() {
        use windows::Win32::Graphics::Gdi::{BITMAP, GetObjectW};
        let _g = render::gdi_lock();
        let mut state = State::new(Config::default()).expect("state");
        state.style.size = 16;
        let h = state.menu_icons().handle(MenuArt::Cpu).expect("bitmap");
        let colors = theme::grid_colors(Some(1), &Default::default(), &Default::default());
        let want = render::premultiply(
            &grids::render(
                &state.grids,
                grids::Icon::Cpu,
                16,
                100,
                &colors.paint(theme::Tone::Ok, false),
            )
            .expect("grid"),
        );
        let mut bm = BITMAP::default();
        // SAFETY: valid handle; the out pointer matches the size passed.
        let n = unsafe {
            GetObjectW(
                h.into(),
                size_of::<BITMAP>() as i32,
                Some((&mut bm as *mut BITMAP).cast()),
            )
        };
        assert!(n > 0);
        // SAFETY: a DIB section's `bmBits` points at its 16 * 16 u32 pixels.
        let got = unsafe { std::slice::from_raw_parts(bm.bmBits.cast::<u32>(), 256) };
        assert_eq!(got, want);
    }

    #[test]
    fn fr_13_ac3_no_gdi_leak_menu_with_icons() {
        use windows::Win32::System::Threading::{
            GR_GDIOBJECTS, GetCurrentProcess, GetGuiResources,
        };
        let _g = render::gdi_lock();
        let count = || {
            // SAFETY: the current-process pseudo-handle is always valid.
            unsafe { GetGuiResources(GetCurrentProcess(), GR_GDIOBJECTS) }
        };
        let mut state = State::new(Config::default()).expect("state");
        let mut round = |i: usize| {
            state.style.size = if i.is_multiple_of(2) { 16 } else { 24 };
            let icons = state.menu_icons();
            let items = menu(Icons::default(), &[3], true, IconStyle::Shapes, |a| {
                icons.handle(a)
            });
            drop(tray::OwnedMenu::build(&items).expect("menu"));
        };
        round(0);
        round(1);
        let before = count();
        for i in 0..1000 {
            round(i);
        }
        // The cache holds six bitmaps of size 24 both before and after (last round is odd).
        assert_eq!(count(), before);
    }

    #[test]
    fn fr_13_ac1_no_ellipsis_and_no_arrow_in_texts() {
        let got = menu(Icons::default(), &[3], true, IconStyle::Shapes, |_| None);
        fn texts(v: &[MenuEntry], out: &mut Vec<String>) {
            for e in v {
                match e {
                    MenuEntry::Item { text, .. } => out.push(text.clone()),
                    MenuEntry::Submenu { text, items, .. } => {
                        out.push(text.clone());
                        texts(items, out);
                    }
                    MenuEntry::Separator => {}
                }
            }
        }
        let mut all = Vec::new();
        texts(&got, &mut all);
        assert!(all.len() > 10);
        assert!(all.iter().all(|t| !t.ends_with('…') && !t.contains('▸')));
    }

    #[test]
    fn fr_13_ac1_built_menu_has_radio_type_on_view_items() {
        use windows::Win32::UI::WindowsAndMessaging::{
            GetMenuItemInfoW, MENUITEMINFOW, MFT_RADIOCHECK, MIIM_FTYPE, MIIM_SUBMENU,
        };
        let built = tray::OwnedMenu::build(&menu(
            Icons::default(),
            &[3],
            true,
            IconStyle::Shapes,
            |_| None,
        ))
        .expect("menu");
        let info = |m, pos, mask| {
            let mut i = MENUITEMINFOW {
                cbSize: size_of::<MENUITEMINFOW>() as u32,
                fMask: mask,
                ..Default::default()
            };
            // SAFETY: valid menu handle; `i` has the right cbSize.
            unsafe { GetMenuItemInfoW(m, pos, true, &mut i).expect("info") };
            i
        };
        let view = info(built.handle(), 1, MIIM_SUBMENU).hSubMenu;
        for pos in 0..2 {
            let t = info(view, pos, MIIM_FTYPE).fType;
            assert_ne!(t.0 & MFT_RADIOCHECK.0, 0, "item {pos}");
        }
    }

    #[test]
    fn fr_2_ac9_set_icon_style_redraws_once_per_visible_icon() {
        let _g = render::gdi_lock();
        let mut state = State::new(Config::default()).expect("state");
        assert_eq!(state.style.icon_style, IconStyle::Shapes);
        let mut ids = Vec::new();
        state
            .set_icon_style(IconStyle::Digits, |id, _, _| {
                ids.push(id);
                Ok(())
            })
            .expect("style");
        let want: Vec<u32> = state
            .slots
            .iter()
            .filter(|s| s.visible)
            .map(|s| s.id)
            .collect();
        assert_eq!(ids, want);
        assert!(!ids.is_empty());
        assert_eq!(state.config.icon_style, IconStyle::Digits);
        let style = state.style;
        assert_eq!(style.icon_style, IconStyle::Digits);
        for slot in state.slots.iter().filter(|s| s.visible) {
            let want = render::pixels(&slot.text, style.size, style.digit_color(slot.look))
                .expect("pixels");
            assert_eq!(icon_pixels(&slot.icon, style.size), want);
        }
        // Same style again: nothing is applied.
        state
            .set_icon_style(IconStyle::Digits, |_, _, _| panic!("apply on same style"))
            .expect("same");
    }

    #[test]
    fn fr_2_ac9_icon_style_toggle_then_save_round_trip() {
        let _g = render::gdi_lock();
        let dir = temp_cfg("style");
        let _ = std::fs::remove_dir_all(&dir);
        let path = config::path_in(&dir);
        let mut state = State::new(Config::default()).expect("state");
        state.config_path = Some(path.clone());
        state
            .set_icon_style(IconStyle::Digits, |_, _, _| Ok(()))
            .expect("style");
        state.save_config();
        let c = config::load(&path, |_, _| panic!("no log"));
        assert_eq!(c.icon_style, IconStyle::Digits);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn fr_8_ac1_countdown_uses_config_minutes() {
        let _g = render::gdi_lock();
        let config = Config {
            timer_minutes: vec![3, 90],
            ..digits()
        };
        let mut state = State::new(config).expect("state");
        let t0 = Instant::now();
        state.timer_command(MenuCommand::Countdown(1), t0);
        assert_eq!(
            state.timer.mode(),
            Mode::Countdown(Duration::from_secs(90 * 60))
        );
        assert!(state.timer.is_running());
        state.timer_command(MenuCommand::Stopwatch, t0);
        state.timer_command(MenuCommand::Countdown(5), t0);
        assert_eq!(state.timer.mode(), Mode::Stopwatch);
    }

    #[test]
    fn fr_5_ac4_choose_countdown_starts() {
        let _g = render::gdi_lock();
        let mut state = State::new(digits()).expect("state");
        let t0 = Instant::now();
        let text = |s: &State| s.slots[Metric::Timer as usize].text.clone();
        state.timer_command(MenuCommand::Countdown(3), t0);
        assert_eq!(
            state.timer.mode(),
            Mode::Countdown(Duration::from_secs(25 * 60))
        );
        assert!(state.timer.is_running());
        state.timer_to(t0, |_, _, _| Ok(()));
        assert_eq!(text(&state), "25");
        state.timer_command(MenuCommand::Reset, t0 + Duration::from_secs(90));
        assert!(!state.timer.is_running());
        state.timer_to(t0 + Duration::from_secs(90), |_, _, _| Ok(()));
        assert_eq!(text(&state), "25");
        state.timer_command(MenuCommand::Stopwatch, t0);
        assert_eq!(state.timer.mode(), Mode::Stopwatch);
        assert!(state.timer.is_running());
    }

    #[test]
    fn fr_5_ac6_s3c_t10_stopped_timer_is_not_redrawn() {
        let _g = render::gdi_lock();
        let mut state = State::new(Config::default()).expect("state");
        let t0 = Instant::now();
        state.timer_to(t0, |_, _, _| Ok(()));
        let h = state.slots[Metric::Timer as usize].icon.handle();
        let mut applied = 0;
        for n in 1..=120 {
            state.timer_to(t0 + Duration::from_secs(n), |_, _, _| {
                applied += 1;
                Ok(())
            });
        }
        assert_eq!(applied, 0);
        assert_eq!(state.slots[Metric::Timer as usize].icon.handle(), h);
        assert_eq!(
            state.slots[Metric::Timer as usize].look.tone,
            theme::Tone::Timer
        );
    }

    #[test]
    fn s3c_t10_running_countdown_redraws_once_per_ring_step() {
        let _g = render::gdi_lock();
        let mut state = State::new(Config::default()).expect("state");
        let t0 = Instant::now();
        state.timer = Timer::new(Mode::Countdown(Duration::from_secs(120)));
        state.timer.toggle(t0);
        state.timer_to(t0, |_, _, _| Ok(()));
        assert_eq!(state.slots[Metric::Timer as usize].look.level, 100);
        let size = u32::try_from(state.style.size).expect("size");
        let (mut expect, mut redraws) = (0, 0);
        let grid = grids::fit(size)
            .and_then(|f| state.grids.get(grids::Icon::Timer, f.s))
            .expect("grid")
            .clone();
        let mut last = grids::step(&grid, true, 100);
        let mut handle = state.slots[Metric::Timer as usize].icon.handle();
        for n in 1..=119 {
            let now = t0 + Duration::from_secs(n);
            state.timer_to(now, |_, _, _| Ok(()));
            let look = state.slots[Metric::Timer as usize].look;
            assert_eq!(look.tone, theme::Tone::Timer);
            let step = grids::step(&grid, true, look.level);
            expect += u32::from(step != last);
            last = step;
            let h = state.slots[Metric::Timer as usize].icon.handle();
            redraws += u32::from(h != handle);
            handle = h;
        }
        assert_eq!(state.slots[Metric::Timer as usize].look.level, 1);
        assert!(expect > 1 && expect < 119, "{expect}");
        assert_eq!(redraws, expect);
    }

    #[test]
    fn fr_4_toggle_visibility() {
        let _g = render::gdi_lock();
        let mut state = State::new(digits()).expect("state");
        assert_eq!(state.toggle(Metric::Cpu), Some(Change::Delete));
        assert_eq!(state.toggle(Metric::Ram), Some(Change::Delete));
        assert!(state.slots[Metric::Timer as usize].visible);
        assert_eq!(state.toggle(Metric::Cpu), Some(Change::Add));
        assert_eq!(state.toggle(Metric::Ram), Some(Change::Add));
    }

    fn temp_cfg(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("traypulse-test-{}-app-{name}", std::process::id()))
    }

    #[test]
    fn fr_8_ac1_state_applies_visible_icons() {
        let _g = render::gdi_lock();
        let mut config = digits();
        config.icons.cpu = false;
        let mut state = State::new(config).expect("state");
        assert!(!state.slots[Metric::Cpu as usize].visible);
        assert!(state.slots[Metric::Ram as usize].visible);
        assert!(state.slots[Metric::Timer as usize].visible);
        let mut ids = Vec::new();
        let mut style = state.style;
        style.color = (style.color + 1) & 0x00FF_FFFF;
        state
            .restyle_to(style, |id, _, _| {
                ids.push(id);
                Ok(())
            })
            .expect("restyle");
        assert_eq!(ids.len(), 2);
        assert!(!ids.contains(&Metric::Cpu.id()));
    }

    #[test]
    fn fr_8_ac3_toggle_updates_config() {
        let _g = render::gdi_lock();
        let mut state = State::new(digits()).expect("state");
        assert_eq!(state.toggle(Metric::Ram), Some(Change::Delete));
        assert!(!state.config.icons.ram);
        assert_eq!(state.toggle(Metric::Ram), Some(Change::Add));
        assert!(state.config.icons.ram);
    }

    #[test]
    fn fr_8_ac3_refused_toggle_keeps_config() {
        let _g = render::gdi_lock();
        let mut config = digits();
        config.icons.cpu = false;
        config.icons.ram = false;
        let mut state = State::new(config.clone()).expect("state");
        // Only CPU is visible now: the last visible icon.
        state.set_visible(Metric::Timer, false);
        state.set_visible(Metric::Cpu, true);
        let before = state.config.clone();
        assert_eq!(state.toggle(Metric::Cpu), None);
        assert_eq!(state.config, before);
    }

    #[test]
    fn fr_8_ac3_toggle_then_save_round_trip() {
        let _g = render::gdi_lock();
        let dir = temp_cfg("save");
        let _ = std::fs::remove_dir_all(&dir);
        let path = config::path_in(&dir);
        let mut state = State::new(digits()).expect("state");
        state.config_path = Some(path.clone());
        assert_eq!(state.toggle(Metric::Cpu), Some(Change::Delete));
        state.save_config();
        let c = config::load(&path, |_, _| panic!("no log"));
        assert!(!c.icons.cpu && c.icons.ram);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn fr_4_hidden_slot_updates_without_apply() {
        let _g = render::gdi_lock();
        let mut state = State::new(digits()).expect("state");
        assert_eq!(state.toggle(Metric::Cpu), Some(Change::Delete));
        state
            .update_to(Metric::Cpu, "42".into(), "tip".into(), |_, _, _| {
                panic!("apply on a hidden slot")
            })
            .expect("update");
        assert_eq!(state.slots[Metric::Cpu as usize].text, "42");
    }

    #[test]
    fn fr_1_2_metric_ids_are_distinct() {
        assert_ne!(Metric::Cpu.id(), Metric::Ram.id());
        assert_ne!(Metric::Cpu.id(), Metric::Timer.id());
        assert_ne!(Metric::Ram.id(), Metric::Timer.id());
        assert_eq!(Metric::Timer.id(), 3);
        assert_eq!(Metric::Gpu.id(), 4);
        assert_eq!(Metric::Mouse.id(), 5);
        assert_eq!(Metric::ALL.len(), 5);
        assert!(Metric::ALL.iter().all(|m| m.id() != 0));
        assert!(
            Metric::ALL
                .iter()
                .all(|a| Metric::ALL.iter().filter(|b| a.id() == b.id()).count() == 1)
        );
    }

    /// Scripted GPU source: results are popped in order; an empty queue is an error.
    struct FakeGpu(std::collections::VecDeque<Option<u32>>);

    impl crate::sources::gpu::GpuTemp for FakeGpu {
        fn read(&mut self) -> Result<u32, Error> {
            self.0.pop_front().flatten().ok_or(Error::Gpu("fake"))
        }
        fn reinit(&mut self) -> Result<(), Error> {
            Ok(())
        }
    }

    fn state_with_gpu(reads: &[Option<u32>]) -> State {
        let mut state = State::new(digits()).expect("state");
        state.set_gpu(Gpu::new(
            Box::new(FakeGpu(reads.iter().copied().collect())),
            state.config.gpu_interval(),
            crate::sources::gpu::GPU_RETRY,
        ));
        state
    }

    #[test]
    fn fr_6_ac1_init_error_hides_icon() {
        let _g = render::gdi_lock();
        let mut state = State::new(digits()).expect("state");
        assert!(!state.slots[Metric::Gpu as usize].visible);
        let t0 = Instant::now();
        for n in 0..10 {
            state.gpu_to(t0 + Duration::from_secs(n), |_, _, _| {
                panic!("apply without a GPU source")
            });
        }
        let other = Style {
            color: state.style.color ^ 0xFF_FFFF,
            ..state.style
        };
        let mut calls = 0;
        state
            .restyle_to(other, |id, _, _| {
                assert_ne!(id, Metric::Gpu.id());
                calls += 1;
                Ok(())
            })
            .expect("restyle");
        assert_eq!(calls, 3);
    }

    #[test]
    fn fr_6_ac4_fake_read_shows_value() {
        let _g = render::gdi_lock();
        let mut state = state_with_gpu(&[Some(54), Some(54), Some(55)]);
        assert!(state.slots[Metric::Gpu as usize].visible);
        let t0 = Instant::now();
        let (mut redraws, mut shown) = (0, vec![]);
        for i in 0..3 {
            let before = state.slots[Metric::Gpu as usize].icon.handle();
            state.gpu_to(t0 + Duration::from_secs(i * 2), |_, _, _| Ok(()));
            let slot = &state.slots[Metric::Gpu as usize];
            redraws += u32::from(slot.icon.handle() != before);
            shown.push(slot.text.clone());
        }
        assert_eq!(shown, ["54", "54", "55"]);
        assert_eq!(redraws, 2);
        assert_eq!(state.slots[Metric::Gpu as usize].tip, "GPU: 55 °C");
    }

    #[test]
    fn fr_6_ac3_fake_error_shows_dash() {
        let _g = render::gdi_lock();
        let mut state = state_with_gpu(&[Some(54), None]);
        let t0 = Instant::now();
        state.gpu_to(t0, |_, _, _| Ok(()));
        assert_eq!(state.slots[Metric::Gpu as usize].text, "54");
        state.gpu_to(t0 + Duration::from_secs(2), |_, _, _| Ok(()));
        let slot = &state.slots[Metric::Gpu as usize];
        assert_eq!(slot.text, render::NO_VALUE);
        assert_eq!(slot.tip, "GPU: –");
        assert!(slot.visible);
    }

    #[test]
    fn fr_5_ac6_stopped_timer_not_redrawn() {
        let _g = render::gdi_lock();
        let mut state = State::new(digits()).expect("state");
        let before = state.slots[Metric::Timer as usize].icon.handle();
        let t0 = Instant::now();
        for n in 0..120 {
            let finished = state.timer_to(t0 + Duration::from_secs(n), |_, _, _| {
                panic!("apply for a stopped timer")
            });
            assert!(!finished);
        }
        assert_eq!(state.slots[Metric::Timer as usize].icon.handle(), before);
    }

    #[test]
    fn fr_5_ac6_running_countdown_redraws_only_on_change() {
        let _g = render::gdi_lock();
        let mut state = State::new(digits()).expect("state");
        let t0 = Instant::now();
        state.timer = Timer::new(Mode::Countdown(Duration::from_secs(120)));
        state.timer.toggle(t0);
        let (mut redraws, mut applies, mut finished) = (0, 0, 0);
        let mut expected = 0;
        let mut last = 0;
        for n in 0..=130 {
            let now = t0 + Duration::from_secs(n);
            let v = timer::icon_value(&state.timer, now);
            if v != last {
                expected += 1;
                last = v;
            }
            let before = state.slots[Metric::Timer as usize].icon.handle();
            finished += u32::from(state.timer_to(now, |_, _, _| {
                applies += 1;
                Ok(())
            }));
            if state.slots[Metric::Timer as usize].icon.handle() != before {
                redraws += 1;
            }
        }
        assert_eq!(redraws, expected);
        assert_eq!(redraws, 62); // 2, then 60 ... 1, then 0
        assert_eq!(applies, 121); // the tip changes every second until the end
        assert_eq!(finished, 1);
    }

    #[test]
    fn fr_5_ac5_notification_once() {
        let _g = render::gdi_lock();
        let mut state = State::new(digits()).expect("state");
        let t0 = Instant::now();
        state.timer_command(MenuCommand::Countdown(0), t0);
        let mut notified = 0;
        for n in [300, 301, 400] {
            if state.timer_to(t0 + Duration::from_secs(n), |_, _, _| Ok(())) {
                notified += 1;
                assert_eq!(state.finished_body(), "Таймер на 5 мин завершён");
            }
        }
        assert_eq!(notified, 1);
    }

    #[test]
    fn fr_5_ac2_finished_reported_when_apply_fails() {
        let _g = render::gdi_lock();
        let mut state = State::new(digits()).expect("state");
        let t0 = Instant::now();
        // Zero length: the icon text stays «0», only the tip changes, so the apply error is returned.
        state.timer = Timer::new(Mode::Countdown(Duration::ZERO));
        state.timer.toggle(t0);
        let fail =
            |_: u32, _: &OwnedIcon, _: &str| Err(Error::Windows(windows::core::Error::empty()));
        assert!(state.timer_to(t0, fail));
        assert!(!state.timer_to(t0 + Duration::from_secs(1), fail));
    }

    #[test]
    fn fr_5_ac4_select_on_timer_icon_maps_to_toggle() {
        let lp = |event: u32, id: u32| LPARAM(((id << 16) | event) as isize);
        let timer = Metric::Timer.id();
        for ev in [NIN_SELECT, NIN_KEYSELECT] {
            assert_eq!(
                classify(WM_TRAY, WPARAM(0), lp(ev, timer), 0xC123),
                Some(Event::TimerToggle)
            );
            for m in [Metric::Cpu, Metric::Ram] {
                assert_eq!(classify(WM_TRAY, WPARAM(0), lp(ev, m.id()), 0xC123), None);
            }
        }
        assert_eq!(
            classify(WM_TRAY, WPARAM(0), lp(WM_CONTEXTMENU, timer), 0xC123),
            Some(Event::ShowMenu { x: 0, y: 0 })
        );
    }

    #[test]
    fn fr_5_ac4_toggle_shows_at_once() {
        let _g = render::gdi_lock();
        let mut state = State::new(digits()).expect("state");
        let t0 = Instant::now();
        let t1 = t0 + Duration::from_secs(5);
        state.toggle_timer(t0);
        state.timer_to(t1, |_, _, _| Ok(()));
        let tip = |s: &State| s.slots[Metric::Timer as usize].tip.clone();
        let running = tip(&state);
        // Pause and show at the same instant: the tip changes now, with one apply, not on the next tick.
        state.toggle_timer(t1);
        let mut applies = 0;
        state.timer_to(t1, |_, _, _| {
            applies += 1;
            Ok(())
        });
        assert_eq!(applies, 1);
        assert_ne!(tip(&state), running);
    }

    fn st(percent: u8, connected: bool, charging: bool) -> Update {
        Update::State(mouse::MouseState {
            connected,
            percent,
            charging,
        })
    }

    #[test]
    fn fr_7_ac6_absent_keeps_icon_hidden() {
        let _g = render::gdi_lock();
        let mut state = State::new(digits()).expect("state");
        assert!(!state.mouse_to(Update::Absent, |_, _, _| panic!("apply")));
        assert!(!state.slots[Metric::Mouse as usize].visible);
        let other = Style {
            color: state.style.color ^ 0xFF_FFFF,
            ..state.style
        };
        let mut calls = 0;
        state
            .restyle_to(other, |id, _, _| {
                assert_ne!(id, Metric::Mouse.id());
                calls += 1;
                Ok(())
            })
            .expect("restyle");
        assert_eq!(calls, 3);
    }

    #[test]
    fn fr_7_ac6_first_state_shows_icon() {
        let _g = render::gdi_lock();
        let mut state = State::new(digits()).expect("state");
        let no_apply = |_: u32, _: &OwnedIcon, _: &str| -> Result<(), Error> { panic!("apply") };
        assert!(!state.mouse_to(Update::Absent, no_apply));
        assert!(state.mouse_to(st(40, true, false), no_apply));
        let slot = &state.slots[Metric::Mouse as usize];
        assert!(slot.visible);
        assert_eq!(slot.text, "40");
        assert_eq!(slot.tip, "Мышь: 40%");
        assert!(!state.mouse_to(st(40, true, false), no_apply));
    }

    #[test]
    fn fr_7_ac6_dock_turns_green_and_back() {
        let _g = render::gdi_lock();
        let mut state = State::new(digits()).expect("state");
        state.mouse_to(st(40, true, false), |_, _, _| Ok(()));
        let mut applies = 0;
        let mut redraws = 0;
        for (charging, tip) in [(true, "Мышь: 40%, заряжается"), (false, "Мышь: 40%")]
        {
            let before = state.slots[Metric::Mouse as usize].icon.handle();
            assert!(!state.mouse_to(st(40, true, charging), |_, _, _| {
                applies += 1;
                Ok(())
            }));
            let slot = &state.slots[Metric::Mouse as usize];
            redraws += u32::from(slot.icon.handle() != before);
            assert_eq!((slot.text.as_str(), slot.look.charging), ("40", charging));
            assert_eq!(slot.tip, tip);
        }
        assert_eq!((redraws, applies), (2, 2));
    }

    #[test]
    fn fr_7_ac6_asleep_and_lost_show_dash() {
        let _g = render::gdi_lock();
        let mut state = State::new(digits()).expect("state");
        state.mouse_to(st(40, true, false), |_, _, _| Ok(()));
        // asleep on the dock: charging byte 1, still a plain dash
        state.mouse_to(st(40, false, true), |_, _, _| Ok(()));
        let slot = &state.slots[Metric::Mouse as usize];
        assert_eq!(
            (slot.text.as_str(), slot.look.charging),
            (render::NO_VALUE, false)
        );
        assert_eq!(slot.tip, "Мышь: спит");
        assert!(!state.mouse_to(Update::Lost, |_, _, _| Ok(())));
        let slot = &state.slots[Metric::Mouse as usize];
        assert_eq!(slot.text, render::NO_VALUE);
        assert_eq!(slot.tip, "Мышь: –");
        assert!(slot.visible);
    }

    #[test]
    fn fr_7_lost_shows_hidden_slot_as_dash() {
        let _g = render::gdi_lock();
        let mut state = State::new(digits()).expect("state");
        assert!(state.mouse_to(Update::Lost, |_, _, _| Ok(())));
        assert!(state.slots[Metric::Mouse as usize].visible);
    }

    #[test]
    fn fr_7_classify_mouse_message() {
        let w = mouse::encode(st(40, true, false));
        assert_eq!(
            classify(WM_APP_MOUSE, WPARAM(w), LPARAM(0), 0xC123),
            Some(Event::Mouse(st(40, true, false)))
        );
        assert_eq!(
            classify(WM_APP_MOUSE, WPARAM(usize::MAX), LPARAM(0), 0xC123),
            None
        );
        assert_ne!(WM_APP_MOUSE, WM_TRAY);
    }

    #[test]
    fn fr_1_2_unrelated_message_is_ignored() {
        assert_eq!(classify(WM_PAINT, WPARAM(0), LPARAM(0), 0xC123), None);
        assert_eq!(classify(0, WPARAM(0), LPARAM(0), 0), None);
    }

    /// Shapes-mode state with icons drawn at `size`.
    fn shape_state(size: i32) -> State {
        let mut state = State::new(Config::default()).expect("state");
        assert_eq!(state.style.icon_style, IconStyle::Shapes);
        // Pinned: the test must not depend on this machine's theme or DPI.
        let style = Style {
            size,
            colors: theme::GRID_DARK,
            ..state.style
        };
        state.restyle_to(style, |_, _, _| Ok(())).expect("size");
        state
    }

    /// Runs `update_look_to` on CPU; returns `(redrawn, applied)`.
    fn cpu_look(state: &mut State, look: Look) -> (bool, bool) {
        let before = state.slots[Metric::Cpu as usize].icon.handle();
        let mut applied = false;
        state
            .update_look_to(Metric::Cpu, "x".into(), "t".into(), look, |_, _, _| {
                applied = true;
                Ok(())
            })
            .expect("update");
        (
            state.slots[Metric::Cpu as usize].icon.handle() != before,
            applied,
        )
    }

    fn lv(level: u8) -> Look {
        Look {
            level,
            ..Look::default()
        }
    }

    #[test]
    fn fr_2_ac12_shapes_redraw_only_when_the_step_changes() {
        let _g = render::gdi_lock();
        let mut state = shape_state(16);
        assert_eq!(cpu_look(&mut state, lv(50)), (true, true));
        // CPU 16 has 10 fill rows: 50 and 51 give the same row fill.
        assert_eq!(cpu_look(&mut state, lv(51)), (false, false));
        assert_eq!(state.slots[Metric::Cpu as usize].look.level, 51);
        assert_eq!(cpu_look(&mut state, lv(100)), (true, true));
    }

    #[test]
    fn fr_2_ac12_tone_and_charging_changes_redraw_once() {
        let _g = render::gdi_lock();
        let mut state = shape_state(16);
        cpu_look(&mut state, lv(50));
        let warn = Look {
            tone: theme::Tone::Warn,
            ..lv(50)
        };
        assert_eq!(cpu_look(&mut state, warn), (true, true));
        assert_eq!(cpu_look(&mut state, warn), (false, false));
        let charging = Look {
            charging: true,
            ..warn
        };
        assert_eq!(cpu_look(&mut state, charging), (true, true));
        assert_eq!(cpu_look(&mut state, charging), (false, false));
    }

    #[test]
    fn fr_2_ac9_slot_pixels_equal_the_shape() {
        let _g = render::gdi_lock();
        let mut state = shape_state(16);
        let look = Look {
            level: 75,
            tone: theme::Tone::Crit,
            charging: false,
        };
        cpu_look(&mut state, look);
        let paint = state.style.colors.paint(theme::Tone::Crit, false);
        let want = grids::render(&state.grids, grids::Icon::Cpu, 16, 75, &paint).expect("render");
        assert_eq!(
            icon_pixels(&state.slots[Metric::Cpu as usize].icon, 16),
            want
        );
    }

    #[test]
    fn fr_2_ac9_icon_style_change_redraws_every_visible_slot_once() {
        let _g = render::gdi_lock();
        let mut state = shape_state(16);
        let digits = Style {
            icon_style: IconStyle::Digits,
            ..state.style
        };
        let mut calls = 0;
        state
            .restyle_to(digits, |_, _, _| {
                calls += 1;
                Ok(())
            })
            .expect("restyle");
        assert_eq!(calls, 3);
        let slot = &state.slots[Metric::Cpu as usize];
        let want = render::pixels(&slot.text, 16, digits.color).expect("px");
        assert_eq!(icon_pixels(&slot.icon, 16), want);
    }

    #[test]
    fn fr_2_ac3_no_gdi_leak_over_10000_shape_icons() {
        use windows::Win32::System::Threading::{
            GR_GDIOBJECTS, GetCurrentProcess, GetGuiResources,
        };
        let _g = render::gdi_lock();
        let state = shape_state(16);
        let count = || {
            // SAFETY: the current-process pseudo-handle is always valid.
            unsafe { GetGuiResources(GetCurrentProcess(), GR_GDIOBJECTS) }
        };
        for size in [16, 32, 40] {
            let style = Style {
                size,
                ..state.style
            };
            drop(draw(Metric::Cpu, "", Look::default(), style, &state.grids).expect("warm-up"));
            let before = count();
            for i in 0..10_000u32 {
                let look = Look {
                    level: (i % 101) as u8,
                    ..Look::default()
                };
                drop(draw(Metric::Cpu, "", look, style, &state.grids).expect("icon"));
            }
            assert_eq!(count(), before, "size {size}");
        }
    }

    fn tone_of(state: &State, m: Metric, v: u32) -> theme::Tone {
        state.look_for(m, Some(v), false).tone
    }

    #[test]
    fn fr_2_ac11_default_thresholds_give_levels_and_tones() {
        use theme::Tone::{Crit, Ok, Warn};
        let _g = render::gdi_lock();
        let s = State::new(Config::default()).expect("state");
        let cpu = [(90, Ok), (91, Warn), (96, Crit)];
        let ram = [(60, Ok), (61, Warn), (86, Crit)];
        for (v, t) in cpu {
            assert_eq!(tone_of(&s, Metric::Cpu, v), t);
        }
        for (v, t) in ram {
            assert_eq!(tone_of(&s, Metric::Ram, v), t);
        }
        let hot = s.look_for(Metric::Gpu, Some(95), false);
        assert_eq!((hot.level, hot.tone), (100, Crit));
        let cold = s.look_for(Metric::Gpu, Some(25), false);
        assert_eq!((cold.level, cold.tone), (0, Ok));
        assert_eq!(s.look_for(Metric::Cpu, Some(42), false).level, 42);
        for (v, charging, t) in [
            (41, false, Ok),
            (40, false, Warn),
            (20, false, Crit),
            (20, true, Ok),
        ] {
            let l = s.look_for(Metric::Mouse, Some(v), charging);
            assert_eq!((l.tone, l.charging, l.level), (t, charging, v as u8));
        }
    }

    #[test]
    fn fr_2_ac11_no_value_is_level_0_no_tone() {
        let _g = render::gdi_lock();
        let s = State::new(Config::default()).expect("state");
        for m in [Metric::Cpu, Metric::Ram, Metric::Gpu, Metric::Mouse] {
            assert_eq!(s.look_for(m, None, false), Look::default());
        }
    }

    #[test]
    fn fr_2_ac11_mouse_asleep_and_lost_are_default_look() {
        let _g = render::gdi_lock();
        let mut state = State::new(Config::default()).expect("state");
        state.mouse_to(st(40, true, true), |_, _, _| Ok(()));
        assert_eq!(
            state.slots[Metric::Mouse as usize].look.tone,
            theme::Tone::Ok
        );
        state.mouse_to(st(15, false, true), |_, _, _| Ok(()));
        assert_eq!(state.slots[Metric::Mouse as usize].look, Look::default());
        state.mouse_to(st(15, true, false), |_, _, _| Ok(()));
        assert_eq!(
            state.slots[Metric::Mouse as usize].look.tone,
            theme::Tone::Crit
        );
        state.mouse_to(Update::Lost, |_, _, _| Ok(()));
        assert_eq!(state.slots[Metric::Mouse as usize].look, Look::default());
    }

    #[test]
    fn fr_2_ac11_gpu_to_stores_level_and_tone() {
        let _g = render::gdi_lock();
        let mut state = State::new(Config::default()).expect("state");
        state.set_gpu(Gpu::new(
            Box::new(FakeGpu([Some(95)].into_iter().collect())),
            state.config.gpu_interval(),
            crate::sources::gpu::GPU_RETRY,
        ));
        state.gpu_to(Instant::now(), |_, _, _| Ok(()));
        let look = state.slots[Metric::Gpu as usize].look;
        assert_eq!((look.level, look.tone), (100, theme::Tone::Crit));
    }

    #[test]
    fn fr_2_ac11_custom_config_changes_the_tone() {
        let _g = render::gdi_lock();
        let cfg = Config {
            cpu_warn: 50,
            ..Config::default()
        };
        let s = State::new(cfg).expect("state");
        assert_eq!(tone_of(&s, Metric::Cpu, 51), theme::Tone::Warn);
    }

    #[test]
    fn fr_2_ac11_theme_change_recolours_a_warn_slot() {
        let _g = render::gdi_lock();
        let mut state = shape_state(16);
        let warn = Look {
            level: 75,
            tone: theme::Tone::Warn,
            charging: false,
        };
        cpu_look(&mut state, warn);
        let before = icon_pixels(&state.slots[Metric::Cpu as usize].icon, 16);
        let style = Style {
            colors: if state.style.colors == theme::GRID_LIGHT {
                theme::GRID_DARK
            } else {
                theme::GRID_LIGHT
            },
            ..state.style
        };
        let mut calls = 0;
        state
            .restyle_to(style, |_, _, _| {
                calls += 1;
                Ok(())
            })
            .expect("restyle");
        assert_eq!(calls, 3);
        assert_ne!(
            icon_pixels(&state.slots[Metric::Cpu as usize].icon, 16),
            before
        );
    }

    /// Runs `update_look_to` on `m`; returns the slot's pixels.
    fn show(state: &mut State, m: Metric, look: Look) -> Vec<u32> {
        state
            .update_look_to(m, "x".into(), "t".into(), look, |_, _, _| Ok(()))
            .expect("update");
        icon_pixels(&state.slots[m as usize].icon, state.style.size)
    }

    #[test]
    fn fr_2_ac11_charging_mouse_is_green_with_the_real_level() {
        let _g = render::gdi_lock();
        let mut state = shape_state(16);
        state.mouse_to(st(15, true, true), |_, _, _| Ok(()));
        let look = state.slots[Metric::Mouse as usize].look;
        assert_eq!(
            look,
            Look {
                level: 15,
                tone: theme::Tone::Ok,
                charging: true
            }
        );
        let paint = state.style.colors.paint(theme::Tone::Ok, false);
        let want = grids::render(&state.grids, grids::Icon::MouseCharging, 16, 15, &paint)
            .expect("render");
        let px = icon_pixels(&state.slots[Metric::Mouse as usize].icon, 16);
        assert_eq!(px, want);
        // Low fill: fewer filled pixels than at 100 %.
        let full = grids::render(&state.grids, grids::Icon::MouseCharging, 16, 100, &paint)
            .expect("render");
        let fill = |p: &[u32]| {
            p.iter()
                .filter(|&&c| c & 0xFF_FFFF == paint.fill.expect("fill")[0])
                .count()
        };
        assert!(fill(&px) < fill(&full));
        // Not charging: the plain mouse grid in the red status colour.
        let look = state.look_for(Metric::Mouse, Some(15), false);
        let plain = show(&mut state, Metric::Mouse, look);
        let red = state.style.colors.paint(theme::Tone::Crit, false);
        let want = grids::render(&state.grids, grids::Icon::Mouse, 16, 15, &red).expect("render");
        assert_eq!(plain, want);
    }

    #[test]
    fn fr_2_ac10_size_below_16_is_a_russian_error() {
        let state = shape_state(16);
        let style = Style {
            size: 15,
            ..state.style
        };
        for m in Metric::ALL {
            match draw(m, "", Look::default(), style, &state.grids) {
                Err(Error::Icon(t)) => assert_eq!(t, "Значок меньше 16 пикселей"),
                other => panic!("expected Error::Icon, got {:?}", other.map(|_| ())),
            }
        }
        let e = Error::Icon(text::ICON_TOO_SMALL);
        assert_eq!(e.to_string(), "icon error: Значок меньше 16 пикселей");
    }

    #[test]
    fn fr_2_ac10_timer_slot_is_drawn_flat() {
        let _g = render::gdi_lock();
        let mut state = shape_state(16);
        let look = Look {
            level: 40,
            tone: theme::Tone::Timer,
            charging: false,
        };
        let px = show(&mut state, Metric::Timer, look);
        let paint = state.style.colors.paint(theme::Tone::Timer, true);
        let want = grids::render(&state.grids, grids::Icon::Timer, 16, 40, &paint).expect("render");
        assert_eq!(px, want);
    }

    /// Shows `v` on a digits slot with the look `look_for` gives and returns the drawn pixels.
    fn digits_shown(state: &mut State, m: Metric, v: u32, charging: bool) -> Vec<u32> {
        let look = state.look_for(m, Some(v), charging);
        state
            .update_look_to(m, v.to_string(), "t".into(), look, |_, _, _| Ok(()))
            .expect("update");
        icon_pixels(&state.slots[m as usize].icon, state.style.size)
    }

    #[test]
    fn fr_11_ac1_digits_take_the_shape_tone_colour() {
        let _g = render::gdi_lock();
        let mut state = State::new(digits()).expect("state");
        let st = state.style;
        let (ok, warn, crit) = (st.color, st.colors.fill[1][0], st.colors.fill[2][0]);
        let cases = [
            (Metric::Cpu, 90, false, ok),
            (Metric::Cpu, 91, false, warn),
            (Metric::Cpu, 96, false, crit),
            (Metric::Ram, 61, false, warn),
            (Metric::Gpu, 91, false, crit),
            (Metric::Mouse, 40, false, warn),
            (Metric::Mouse, 20, false, crit),
            (Metric::Mouse, 10, true, st.charge_color),
        ];
        for (m, v, charging, colour) in cases {
            let want = render::pixels(&v.to_string(), st.size, colour).expect("px");
            assert_eq!(digits_shown(&mut state, m, v, charging), want, "{m:?} {v}");
        }
    }

    #[test]
    fn fr_11_ac5_tone_change_redraws_digits_once() {
        use theme::Tone::{Crit, Warn};
        let _g = render::gdi_lock();
        let mut state = State::new(digits()).expect("state");
        let mut applies = 0;
        for tone in [theme::Tone::Ok, Warn, Warn, Crit, Crit] {
            let look = Look {
                tone,
                ..Look::default()
            };
            state
                .update_look_to(Metric::Cpu, "40".into(), "t".into(), look, |_, _, _| {
                    applies += 1;
                    Ok(())
                })
                .expect("update");
        }
        // "40" appears (text change), then Warn and Crit; the repeated tones are no-ops
        assert_eq!(applies, 3);
    }

    #[test]
    fn fr_11_ac5_tone_without_colour_change_does_not_redraw() {
        use theme::Tone;
        let _g = render::gdi_lock();
        let mut state = State::new(digits()).expect("state");
        state
            .update_look_to(
                Metric::Cpu,
                "40".into(),
                "t".into(),
                Look::default(),
                |_, _, _| Ok(()),
            )
            .expect("update");
        for tone in [Tone::Ok, Tone::Timer, Tone::None] {
            let look = Look {
                tone,
                ..Look::default()
            };
            state
                .update_look_to(Metric::Cpu, "40".into(), "t".into(), look, |_, _, _| {
                    panic!("apply on a tone change without a colour change")
                })
                .expect("update");
        }
    }

    #[test]
    fn fr_11_ac5_theme_change_recolours_a_warn_digit() {
        let _g = render::gdi_lock();
        let mut state = State::new(digits()).expect("state");
        digits_shown(&mut state, Metric::Cpu, 91, false);
        let light = Style {
            color: theme::text_color(Some(1)),
            colors: theme::GRID_LIGHT,
            ..state.style
        };
        let dark = Style {
            color: theme::text_color(Some(0)),
            colors: theme::GRID_DARK,
            ..state.style
        };
        for style in [light, dark] {
            state.restyle_to(style, |_, _, _| Ok(())).expect("restyle");
            let want = render::pixels("91", style.size, style.colors.fill[1][0]).expect("px");
            let slot = &state.slots[Metric::Cpu as usize];
            assert_eq!(icon_pixels(&slot.icon, style.size), want);
        }
    }

    #[test]
    fn fr_11_ac3_colour_override_reaches_the_digits() {
        let warn = 0x12_3456;
        let mut config = digits();
        config.colors.dark.warn = Some(warn);
        config.colors.light.warn = Some(warn);
        let style = current_style(&config);
        let look = Look {
            tone: theme::Tone::Warn,
            ..Look::default()
        };
        assert_eq!(style.digit_color(look), warn);
        let timer = Look {
            tone: theme::Tone::Timer,
            ..Look::default()
        };
        assert_eq!(style.digit_color(timer), style.color);
    }

    #[test]
    fn fr_13_ac2_hidden_gpu_stays_hidden() {
        let _g = render::gdi_lock();
        let mut config = digits();
        config.icons.gpu = false;
        let mut state = State::new(config).expect("state");
        state.set_gpu(Gpu::new(
            Box::new(FakeGpu([Some(50)].into_iter().collect())),
            state.config.gpu_interval(),
            crate::sources::gpu::GPU_RETRY,
        ));
        assert!(!state.slots[Metric::Gpu as usize].visible);
        state.gpu_to(Instant::now(), |_, _, _| panic!("apply"));
        let slot = &state.slots[Metric::Gpu as usize];
        assert!(!slot.visible);
        assert_eq!(slot.text, "50");
    }

    #[test]
    fn fr_13_ac2_hidden_mouse_stays_hidden_until_toggled() {
        let _g = render::gdi_lock();
        let mut config = digits();
        config.icons.mouse = false;
        let mut state = State::new(config).expect("state");
        assert!(!state.mouse_to(st(40, true, false), |_, _, _| panic!("apply")));
        assert!(!state.mouse_to(Update::Lost, |_, _, _| panic!("apply")));
        assert!(!state.slots[Metric::Mouse as usize].visible);
        assert_eq!(state.toggle(Metric::Mouse), Some(Change::Add));
        assert!(state.slots[Metric::Mouse as usize].visible);
        assert!(state.config.icons.mouse);
    }

    #[test]
    fn fr_13_ac2_toggle_without_source_is_quiet() {
        let _g = render::gdi_lock();
        let mut state = State::new(digits()).expect("state");
        assert_eq!(state.toggle(Metric::Gpu), Some(Change::Quiet));
        assert!(!state.config.icons.gpu);
        assert_eq!(state.toggle(Metric::Gpu), Some(Change::Quiet));
        assert!(state.config.icons.gpu && !state.slots[Metric::Gpu as usize].visible);
        assert_eq!(state.toggle(Metric::Mouse), Some(Change::Quiet));
        assert!(!state.config.icons.mouse);
    }

    #[test]
    fn fr_13_ac2_timer_can_be_hidden_and_shown() {
        let _g = render::gdi_lock();
        let mut state = State::new(digits()).expect("state");
        assert_eq!(state.toggle(Metric::Timer), Some(Change::Delete));
        assert!(!state.config.icons.timer && !state.slots[Metric::Timer as usize].visible);
        assert_eq!(state.toggle(Metric::Timer), Some(Change::Add));
        assert!(state.config.icons.timer && state.slots[Metric::Timer as usize].visible);
    }

    #[test]
    fn fr_13_ac2_last_shown_slot_is_refused_even_the_mouse() {
        let _g = render::gdi_lock();
        let mut state = State::new(digits()).expect("state");
        state.mouse_to(st(40, true, false), |_, _, _| Ok(()));
        for m in [Metric::Cpu, Metric::Ram, Metric::Timer] {
            assert_eq!(state.toggle(m), Some(Change::Delete));
        }
        let before = state.config.clone();
        assert_eq!(state.toggle(Metric::Mouse), None);
        assert_eq!(state.config, before);
    }

    #[test]
    fn fr_13_ac2_config_without_timer_starts_hidden() {
        let _g = render::gdi_lock();
        let mut config = digits();
        config.icons.timer = false;
        let state = State::new(config).expect("state");
        assert!(!state.slots[Metric::Timer as usize].visible);
        assert!(state.slots[Metric::Cpu as usize].visible);
    }

    #[test]
    fn fr_13_ac2_end_notification_uses_first_shown_icon() {
        let _g = render::gdi_lock();
        let mut state = State::new(digits()).expect("state");
        assert_eq!(state.notify_id(), Metric::Timer.id());
        state.toggle(Metric::Timer);
        assert_eq!(state.notify_id(), Metric::Cpu.id());
    }
}
