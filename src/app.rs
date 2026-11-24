//! Application state and message classification (pure, testable without a window).

use crate::tray::OwnedIcon;
use windows::Win32::Foundation::{LPARAM, WPARAM};

/// What a window message means for the app.
#[derive(Debug, PartialEq, Eq)]
pub enum Event {
    /// Explorer restarted; every icon must be added again.
    TaskbarCreated,
}

/// Maps a window message to an app event; `None` means "not ours".
pub fn classify(msg: u32, _wparam: WPARAM, _lparam: LPARAM, taskbar_created: u32) -> Option<Event> {
    // A registered id is never 0, so an unset id cannot match by accident.
    (taskbar_created != 0 && msg == taskbar_created).then_some(Event::TaskbarCreated)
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
    fn fr_1_2_unrelated_message_is_ignored() {
        assert_eq!(classify(WM_PAINT, WPARAM(0), LPARAM(0), 0xC123), None);
        assert_eq!(classify(0, WPARAM(0), LPARAM(0), 0), None);
    }
}
