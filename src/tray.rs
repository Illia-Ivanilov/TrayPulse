//! Thin wrappers over `Shell_NotifyIconW` and icon handles.

use crate::error::Error;
use crate::render::OwnedIcon;
use windows::Win32::Foundation::HWND;
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::UI::Shell::{
    NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_SHOWTIP, NIF_TIP, NIIF_INFO, NIM_ADD, NIM_DELETE,
    NIM_MODIFY, NIM_SETVERSION, NOTIFYICON_VERSION_4, NOTIFYICONDATAW, Shell_NotifyIconW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DestroyMenu, HMENU, MF_CHECKED, MF_SEPARATOR, MF_STRING,
    PostMessageW, SetForegroundWindow, TPM_BOTTOMALIGN, TPM_RIGHTBUTTON, TrackPopupMenu, WM_APP,
    WM_NULL,
};
use windows::core::PCWSTR;

/// Callback message of all tray icons (FR-1.2).
pub const WM_TRAY: u32 = WM_APP + 1;

/// Owned popup menu; destroyed on drop.
pub struct OwnedMenu(HMENU);

impl OwnedMenu {
    /// Popup menu with one text item per `(command id, text, checked)`; id 0 is a separator.
    pub fn new(items: &[(u16, &str, bool)]) -> Result<OwnedMenu, Error> {
        // SAFETY: creates a fresh menu; owned by the wrapper from here on.
        let menu = OwnedMenu(unsafe { CreatePopupMenu()? });
        for (id, text, checked) in items {
            if *id == 0 {
                // SAFETY: valid menu; a separator ignores id and text.
                unsafe { AppendMenuW(menu.0, MF_SEPARATOR, 0, PCWSTR::null())? };
                continue;
            }
            let wide: Vec<u16> = text.encode_utf16().chain(Some(0)).collect();
            // SAFETY: valid menu; `wide` is NUL-terminated and the menu copies it.
            let flags = if *checked {
                MF_STRING | MF_CHECKED
            } else {
                MF_STRING
            };
            unsafe { AppendMenuW(menu.0, flags, *id as usize, PCWSTR(wide.as_ptr()))? };
        }
        Ok(menu)
    }
}

impl Drop for OwnedMenu {
    fn drop(&mut self) {
        // SAFETY: the menu is owned and destroyed exactly once.
        unsafe {
            let _ = DestroyMenu(self.0);
        }
    }
}

/// Shows the menu at screen point (x, y); the chosen item arrives as `WM_COMMAND`.
pub fn show_menu(hwnd: HWND, menu: &OwnedMenu, x: i32, y: i32) {
    // SAFETY: valid window and menu. SetForegroundWindow lets a click outside close the menu;
    // the WM_NULL post afterwards is required by the TrackPopupMenu remarks.
    unsafe {
        let _ = SetForegroundWindow(hwnd);
        let _ = TrackPopupMenu(
            menu.0,
            TPM_RIGHTBUTTON | TPM_BOTTOMALIGN,
            x,
            y,
            None,
            hwnd,
            None,
        );
        let _ = PostMessageW(Some(hwnd), WM_NULL, WPARAM(0), LPARAM(0));
    }
}

/// Copies `s` into a fixed UTF-16 buffer: truncated to `N - 1` units, always NUL-terminated.
pub fn copy_wide<const N: usize>(s: &str) -> [u16; N] {
    let mut buf = [0u16; N];
    for (dst, src) in buf.iter_mut().take(N - 1).zip(s.encode_utf16()) {
        *dst = src;
    }
    buf
}

fn data(hwnd: HWND, id: u32) -> NOTIFYICONDATAW {
    NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: id,
        ..Default::default()
    }
}

/// Adds the icon and switches it to `NOTIFYICON_VERSION_4`.
pub fn add(hwnd: HWND, id: u32, icon: &OwnedIcon, tip: &str) -> Result<(), Error> {
    let mut nid = data(hwnd, id);
    nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP;
    nid.uCallbackMessage = WM_TRAY;
    nid.hIcon = icon.handle();
    nid.szTip = copy_wide::<128>(tip);
    // SAFETY: `nid` is fully initialised with the right cbSize and outlives the calls.
    unsafe {
        Shell_NotifyIconW(NIM_ADD, &nid).ok()?;
        nid.Anonymous.uVersion = NOTIFYICON_VERSION_4;
        if let Err(e) = Shell_NotifyIconW(NIM_SETVERSION, &nid).ok() {
            // Do not leave a version-0 icon behind.
            let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
            return Err(e.into());
        }
    }
    Ok(())
}

/// Replaces picture and tooltip of an existing icon (`NIM_MODIFY`). `NIF_SHOWTIP` keeps the
/// standard tooltip under `NOTIFYICON_VERSION_4`, as in `add`.
pub fn modify(hwnd: HWND, id: u32, icon: &OwnedIcon, tip: &str) -> Result<(), Error> {
    let mut nid = data(hwnd, id);
    nid.uFlags = NIF_ICON | NIF_TIP | NIF_SHOWTIP;
    nid.hIcon = icon.handle();
    nid.szTip = copy_wide::<128>(tip);
    // SAFETY: `nid` is initialised with the right cbSize and outlives the call.
    unsafe { Shell_NotifyIconW(NIM_MODIFY, &nid).ok()? };
    Ok(())
}

/// Balloon / toast notification on an existing icon; picture and tooltip stay as they are.
pub fn notify(hwnd: HWND, id: u32, title: &str, body: &str) -> Result<(), Error> {
    let mut nid = data(hwnd, id);
    nid.uFlags = NIF_INFO | NIF_SHOWTIP;
    nid.dwInfoFlags = NIIF_INFO;
    nid.szInfoTitle = copy_wide::<64>(title);
    nid.szInfo = copy_wide::<256>(body);
    // SAFETY: `nid` is initialised with the right cbSize and outlives the call.
    unsafe { Shell_NotifyIconW(NIM_MODIFY, &nid).ok()? };
    Ok(())
}

/// Removes the icon; failure (already gone) is ignored.
pub fn delete(hwnd: HWND, id: u32) {
    let nid = data(hwnd, id);
    // SAFETY: `nid` has the right cbSize and outlives the call.
    unsafe {
        let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fr_1_3_owned_menu_destroyed_on_drop() {
        use windows::Win32::UI::WindowsAndMessaging::IsMenu;
        let menu = OwnedMenu::new(&[(1, "x", false)]).expect("menu");
        let raw = menu.0;
        // SAFETY: IsMenu validates any handle value.
        assert!(unsafe { IsMenu(raw) }.as_bool());
        drop(menu);
        // SAFETY: IsMenu validates any handle value.
        assert!(!unsafe { IsMenu(raw) }.as_bool());
    }

    #[test]
    fn fr_1_2_tip_fits_sz_tip() {
        let short = copy_wide::<128>("ab");
        assert_eq!(&short[..3], &[b'a' as u16, b'b' as u16, 0]);
        let long = copy_wide::<128>(&"x".repeat(500));
        assert_eq!(long[126], b'x' as u16);
        assert_eq!(long[127], 0);
    }

    #[test]
    fn fr_5_menu_separator() {
        use windows::Win32::UI::WindowsAndMessaging::{
            GetMenuItemCount, GetMenuState, MF_BYPOSITION,
        };
        let menu = OwnedMenu::new(&[(1, "x", false), (0, "", false)]).expect("menu");
        // SAFETY: valid menu handle; both calls only read.
        unsafe {
            assert_eq!(GetMenuItemCount(Some(menu.0)), 2);
            assert_ne!(GetMenuState(menu.0, 1, MF_BYPOSITION) & MF_SEPARATOR.0, 0);
        }
    }

    #[test]
    fn fr_5_ac5_copy_wide_truncates() {
        fn check<const N: usize>() {
            let short = copy_wide::<N>("ab");
            assert_eq!(&short[..3], &[b'a' as u16, b'b' as u16, 0]);
            let long = copy_wide::<N>(&"x".repeat(500));
            assert_eq!(long[N - 2], b'x' as u16);
            assert_eq!(long[N - 1], 0);
        }
        check::<64>();
        check::<256>();
    }

    #[test]
    fn fr_4_menu_item_checked() {
        use windows::Win32::UI::WindowsAndMessaging::{GetMenuState, MF_BYCOMMAND};
        let menu = OwnedMenu::new(&[(1, "x", true), (2, "y", false)]).expect("menu");
        // SAFETY: valid menu handle; GetMenuState only reads.
        let state = |id| unsafe { GetMenuState(menu.0, id, MF_BYCOMMAND) };
        assert_ne!(state(1) & MF_CHECKED.0, 0);
        assert_eq!(state(2) & MF_CHECKED.0, 0);
    }
}
