//! Application state and message classification (pure, testable without a window).

use crate::error::Error;
use crate::render::{self, OwnedIcon};
use crate::tray::{self, WM_TRAY};
use crate::{log, theme};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::HiDpi::{GetDpiForSystem, GetSystemMetricsForDpi};
use windows::Win32::UI::WindowsAndMessaging::{
    SM_CXSMICON, WM_COMMAND, WM_CONTEXTMENU, WM_DISPLAYCHANGE, WM_SETTINGCHANGE,
};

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
}

/// Items of the context menu; ids are the `WM_COMMAND` identifiers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuCommand {
    Exit,
}

impl MenuCommand {
    pub const fn id(self) -> u16 {
        match self {
            MenuCommand::Exit => 1,
        }
    }

    pub fn from_id(id: u16) -> Option<MenuCommand> {
        [MenuCommand::Exit].into_iter().find(|c| c.id() == id)
    }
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
        // Any setting change (incl. ImmersiveColorSet) re-reads the style; see docs/decisions.md.
        WM_DISPLAYCHANGE | WM_SETTINGCHANGE => Some(Event::StyleChanged),
        WM_COMMAND => MenuCommand::from_id((wparam.0 & 0xFFFF) as u16).map(Event::Command),
        _ => None,
    }
}

/// How icons are drawn: pixel size and text colour (0xRRGGBB).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Style {
    pub size: i32,
    pub color: u32,
}

/// Used when the system reports a non-positive small-icon size.
const FALLBACK_ICON_SIZE: i32 = 16;

/// Small-icon size at the system DPI (per spec) and the colour for the current theme.
pub fn current_style() -> Style {
    // SAFETY: plain queries without arguments or pointers.
    let size = unsafe { GetSystemMetricsForDpi(SM_CXSMICON, GetDpiForSystem()) };
    Style {
        size: if size > 0 { size } else { FALLBACK_ICON_SIZE },
        color: theme::text_color(theme::read_light_theme()),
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

/// State reachable from the window procedure.
pub struct State {
    pub taskbar_created: u32,
    pub icon: OwnedIcon,
    pub style: Style,
    /// Text currently drawn into the icon.
    pub text: String,
}

impl State {
    pub fn new(taskbar_created: u32) -> Result<State, Error> {
        let style = current_style();
        let text = render::format_value(None);
        let icon = render::icon(&text, style.size, style.color)?;
        Ok(State {
            taskbar_created,
            icon,
            style,
            text,
        })
    }

    /// Re-reads the style and redraws the icon in place (`NIM_MODIFY`) only if it changed.
    pub fn restyle(&mut self, hwnd: HWND, ids: &[u32]) -> Result<(), Error> {
        self.restyle_to(current_style(), |icon| {
            // try_for_each stops at the first failing id; the rest are re-added on TaskbarCreated.
            ids.iter().try_for_each(|&id| tray::modify(hwnd, id, icon))
        })
    }

    /// Switches to `style`; does nothing (no `apply`, same icon) if it equals the current one.
    pub fn restyle_to(
        &mut self,
        style: Style,
        apply: impl FnOnce(&OwnedIcon) -> Result<(), Error>,
    ) -> Result<(), Error> {
        if style == self.style {
            return Ok(());
        }
        let new = render::icon(&self.text, style.size, style.color)?;
        self.style = style;
        replace_icon(&mut self.icon, new, apply);
        Ok(())
    }

    /// Explorer restarted: redraw with the current style and add every icon again. A failed
    /// redraw keeps the old icon and style; each failed add is logged on its own.
    pub fn readd(&mut self, hwnd: HWND, ids: &[u32], tip: &str) {
        let style = current_style();
        match render::icon(&self.text, style.size, style.color) {
            Ok(icon) => {
                self.style = style;
                self.icon = icon;
            }
            Err(e) => log::log("ERROR", &e.to_string()),
        }
        for &id in ids {
            if let Err(e) = tray::add(hwnd, id, &self.icon, tip) {
                log::log("ERROR", &e.to_string());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::UI::WindowsAndMessaging::WM_PAINT;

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
        let mut state = State::new(0).expect("state");
        let before = state.icon.handle();
        let same = state.style;
        let mut calls = 0;
        state
            .restyle_to(same, |_| {
                calls += 1;
                Ok(())
            })
            .expect("restyle");
        assert_eq!(calls, 0);
        assert_eq!(state.icon.handle(), before);
        let other = Style {
            color: same.color ^ 0xFF_FFFF,
            ..same
        };
        state
            .restyle_to(other, |_| {
                calls += 1;
                Ok(())
            })
            .expect("restyle");
        assert_eq!(calls, 1);
        assert_eq!(state.style, other);
        assert_ne!(state.icon.handle(), before);
    }

    #[test]
    fn fr_1_2_unrelated_message_is_ignored() {
        assert_eq!(classify(WM_PAINT, WPARAM(0), LPARAM(0), 0xC123), None);
        assert_eq!(classify(0, WPARAM(0), LPARAM(0), 0), None);
    }
}
