//! Application state and message classification (pure, testable without a window).

use crate::render::OwnedIcon;
use crate::tray::WM_TRAY;
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{WM_COMMAND, WM_CONTEXTMENU};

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
        WM_COMMAND => MenuCommand::from_id((wparam.0 & 0xFFFF) as u16).map(Event::Command),
        _ => None,
    }
}

/// State reachable from the window procedure.
pub struct State {
    pub taskbar_created: u32,
    pub icon: OwnedIcon,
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
    fn fr_1_2_unrelated_message_is_ignored() {
        assert_eq!(classify(WM_PAINT, WPARAM(0), LPARAM(0), 0xC123), None);
        assert_eq!(classify(0, WPARAM(0), LPARAM(0), 0), None);
    }
}
