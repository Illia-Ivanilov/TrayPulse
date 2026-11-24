//! Thin wrappers over `Shell_NotifyIconW` and icon handles.

use crate::error::Error;
use windows::Win32::Foundation::HWND;
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::UI::Shell::{
    NIF_ICON, NIF_MESSAGE, NIF_SHOWTIP, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_SETVERSION,
    NOTIFYICON_VERSION_4, NOTIFYICONDATAW, Shell_NotifyIconW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CopyIcon, CreatePopupMenu, DestroyIcon, DestroyMenu, HICON, HMENU,
    IDI_APPLICATION, LoadIconW, MF_STRING, PostMessageW, SetForegroundWindow, TPM_BOTTOMALIGN,
    TPM_RIGHTBUTTON, TrackPopupMenu, WM_APP, WM_NULL,
};
use windows::core::PCWSTR;

/// Callback message of all tray icons (FR-1.2).
pub const WM_TRAY: u32 = WM_APP + 1;

/// Owned `HICON`; destroyed on drop.
pub struct OwnedIcon(HICON);

impl OwnedIcon {
    /// Owned copy of the stock application icon (a shared `LoadIconW` handle must not be destroyed).
    pub fn stock() -> Result<OwnedIcon, Error> {
        // SAFETY: loads a shared system icon; the copy below is the one we own.
        let shared = unsafe { LoadIconW(None, IDI_APPLICATION)? };
        // SAFETY: `shared` is a valid icon handle.
        Ok(OwnedIcon(unsafe { CopyIcon(shared)? }))
    }
}

impl Drop for OwnedIcon {
    fn drop(&mut self) {
        // SAFETY: the handle is an owned copy and is destroyed exactly once.
        unsafe {
            let _ = DestroyIcon(self.0);
        }
    }
}

/// Owned popup menu; destroyed on drop.
pub struct OwnedMenu(HMENU);

impl OwnedMenu {
    /// Popup menu with one text item per `(command id, text)`.
    pub fn new(items: &[(u16, &str)]) -> Result<OwnedMenu, Error> {
        // SAFETY: creates a fresh menu; owned by the wrapper from here on.
        let menu = OwnedMenu(unsafe { CreatePopupMenu()? });
        for (id, text) in items {
            let wide: Vec<u16> = text.encode_utf16().chain(Some(0)).collect();
            // SAFETY: valid menu; `wide` is NUL-terminated and the menu copies it.
            unsafe { AppendMenuW(menu.0, MF_STRING, *id as usize, PCWSTR(wide.as_ptr()))? };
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

/// Copies `s` into a `szTip` buffer: truncated to 127 UTF-16 units, always NUL-terminated.
pub fn copy_tip(s: &str) -> [u16; 128] {
    let mut buf = [0u16; 128];
    for (dst, src) in buf.iter_mut().take(127).zip(s.encode_utf16()) {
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
    nid.hIcon = icon.0;
    nid.szTip = copy_tip(tip);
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
    use windows::Win32::UI::WindowsAndMessaging::{GetIconInfo, ICONINFO};

    #[test]
    fn fr_1_2_owned_icon_destroyed_on_drop() {
        let icon = OwnedIcon::stock().expect("stock icon");
        let raw = icon.0;
        let mut info = ICONINFO::default();
        // SAFETY: valid handle, valid out pointer. Bitmaps are freed by the test below only if it succeeds.
        assert!(unsafe { GetIconInfo(raw, &mut info) }.is_ok());
        use windows::Win32::Graphics::Gdi::DeleteObject;
        // SAFETY: bitmaps returned by GetIconInfo belong to the caller.
        unsafe {
            let _ = DeleteObject(info.hbmMask.into());
            let _ = DeleteObject(info.hbmColor.into());
        }
        drop(icon);
        // SAFETY: the stale handle is only passed to an API that validates it.
        assert!(unsafe { GetIconInfo(raw, &mut info) }.is_err());
    }

    #[test]
    fn fr_1_3_owned_menu_destroyed_on_drop() {
        use windows::Win32::UI::WindowsAndMessaging::IsMenu;
        let menu = OwnedMenu::new(&[(1, "x")]).expect("menu");
        let raw = menu.0;
        // SAFETY: IsMenu validates any handle value.
        assert!(unsafe { IsMenu(raw) }.as_bool());
        drop(menu);
        // SAFETY: IsMenu validates any handle value.
        assert!(!unsafe { IsMenu(raw) }.as_bool());
    }

    #[test]
    fn fr_1_2_tip_fits_sz_tip() {
        let short = copy_tip("ab");
        assert_eq!(&short[..3], &[b'a' as u16, b'b' as u16, 0]);
        let long = copy_tip(&"x".repeat(500));
        assert_eq!(long[126], b'x' as u16);
        assert_eq!(long[127], 0);
    }
}
