//! Thin wrappers over `Shell_NotifyIconW` and icon handles.

use crate::error::Error;
use crate::render::OwnedIcon;
use windows::Win32::Foundation::HWND;
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::Graphics::Gdi::HBITMAP;
use windows::Win32::UI::Shell::{
    NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_SHOWTIP, NIF_TIP, NIIF_INFO, NIM_ADD, NIM_DELETE,
    NIM_MODIFY, NIM_SETVERSION, NOTIFYICON_VERSION_4, NOTIFYICONDATAW, Shell_NotifyIconW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreatePopupMenu, DestroyMenu, HMENU, InsertMenuItemW, MB_ICONINFORMATION, MB_OK, MENUITEMINFOW,
    MFS_CHECKED, MFS_UNCHECKED, MFT_RADIOCHECK, MFT_SEPARATOR, MFT_STRING, MIIM_BITMAP, MIIM_FTYPE,
    MIIM_ID, MIIM_STATE, MIIM_STRING, MIIM_SUBMENU, MessageBoxW, PostMessageW, SetForegroundWindow,
    TPM_BOTTOMALIGN, TPM_RIGHTBUTTON, TrackPopupMenu, WM_APP, WM_NULL,
};
use windows::core::{PCWSTR, PWSTR};

/// Callback message of all tray icons (FR-1.2).
pub const WM_TRAY: u32 = WM_APP + 1;

/// Marker in front of a menu item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    None,
    /// Check mark when `true`.
    Check(bool),
    /// Radio bullet when `true`; every radio item carries the radio type so the group stays valid.
    Radio(bool),
}

/// Pure description of a menu; `OwnedMenu::build` turns it into Win32 menus.
#[derive(Debug, Clone, PartialEq)]
pub enum MenuEntry {
    Item {
        id: u16,
        text: String,
        mark: Mark,
        /// Not owned by the menu: the caller keeps it alive while the menu is shown and frees it.
        bitmap: Option<HBITMAP>,
    },
    Separator,
    Submenu {
        text: String,
        bitmap: Option<HBITMAP>,
        items: Vec<MenuEntry>,
    },
}

/// Owned popup menu; destroyed on drop (submenus with it).
pub struct OwnedMenu(HMENU);

impl OwnedMenu {
    #[cfg(test)]
    pub fn handle(&self) -> HMENU {
        self.0
    }

    /// Popup menu for `entries`, inserted in order.
    pub fn build(entries: &[MenuEntry]) -> Result<OwnedMenu, Error> {
        // SAFETY: creates a fresh menu; owned by the wrapper from here on, so an early return
        // destroys it together with the submenus already inserted.
        let menu = OwnedMenu(unsafe { CreatePopupMenu()? });
        for entry in entries {
            let mut info = MENUITEMINFOW {
                cbSize: size_of::<MENUITEMINFOW>() as u32,
                ..Default::default()
            };
            let mut wide: Vec<u16> = Vec::new();
            let mut submenu = None;
            let bitmap = match entry {
                MenuEntry::Separator => {
                    info.fMask = MIIM_FTYPE;
                    info.fType = MFT_SEPARATOR;
                    None
                }
                MenuEntry::Item {
                    id,
                    text,
                    mark,
                    bitmap,
                } => {
                    info.fMask = MIIM_ID | MIIM_STRING | MIIM_FTYPE | MIIM_STATE;
                    info.fType = match mark {
                        Mark::Radio(_) => MFT_STRING | MFT_RADIOCHECK,
                        _ => MFT_STRING,
                    };
                    info.fState = match mark {
                        Mark::Check(true) | Mark::Radio(true) => MFS_CHECKED,
                        _ => MFS_UNCHECKED,
                    };
                    info.wID = u32::from(*id);
                    wide = text.encode_utf16().chain(Some(0)).collect();
                    *bitmap
                }
                MenuEntry::Submenu {
                    text,
                    bitmap,
                    items,
                } => {
                    info.fMask = MIIM_STRING | MIIM_FTYPE | MIIM_SUBMENU;
                    info.fType = MFT_STRING;
                    let sub = OwnedMenu::build(items)?;
                    info.hSubMenu = sub.0;
                    submenu = Some(sub);
                    wide = text.encode_utf16().chain(Some(0)).collect();
                    *bitmap
                }
            };
            if let Some(b) = bitmap {
                info.fMask |= MIIM_BITMAP;
                info.hbmpItem = b;
            }
            if !wide.is_empty() {
                info.dwTypeData = PWSTR(wide.as_mut_ptr());
            }
            // `u32::MAX` by position appends the item at the end.
            // SAFETY: valid menu; `info` has the right cbSize and `wide` is NUL-terminated and
            // outlives the call (the menu copies it).
            unsafe { InsertMenuItemW(menu.0, u32::MAX, true, &info)? };
            // The parent owns the submenu only after a successful insert.
            if let Some(sub) = submenu {
                std::mem::forget(sub);
            }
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

/// Modal message box owned by `hwnd`; call it outside any state borrow (it runs a message loop).
pub fn about_box(hwnd: HWND, caption: &str, text: &str) {
    let wide = |s: &str| -> Vec<u16> { s.encode_utf16().chain(Some(0)).collect() };
    let (t, c) = (wide(text), wide(caption));
    // SAFETY: both buffers are NUL-terminated and outlive the call.
    unsafe {
        MessageBoxW(
            Some(hwnd),
            PCWSTR(t.as_ptr()),
            PCWSTR(c.as_ptr()),
            MB_OK | MB_ICONINFORMATION,
        );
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
    use windows::Win32::UI::WindowsAndMessaging::{
        GetMenuItemCount, GetMenuItemInfoW, GetMenuState, IsMenu, MF_BYCOMMAND, MF_CHECKED,
    };

    fn item(id: u16, text: &str, mark: Mark) -> MenuEntry {
        MenuEntry::Item {
            id,
            text: text.into(),
            mark,
            bitmap: None,
        }
    }

    /// `GetMenuItemInfoW` of the item at `pos` with id, type, state, submenu and bitmap requested.
    fn read(menu: HMENU, pos: u32) -> MENUITEMINFOW {
        let mut info = MENUITEMINFOW {
            cbSize: size_of::<MENUITEMINFOW>() as u32,
            fMask: MIIM_ID | MIIM_FTYPE | MIIM_STATE | MIIM_SUBMENU | MIIM_BITMAP,
            ..Default::default()
        };
        // SAFETY: valid menu; `info` has the right cbSize and no string is requested.
        unsafe { GetMenuItemInfoW(menu, pos, true, &mut info).expect("item info") };
        info
    }

    fn is_menu(h: HMENU) -> bool {
        // SAFETY: IsMenu validates any handle value.
        unsafe { IsMenu(h) }.as_bool()
    }

    #[test]
    fn fr_1_3_owned_menu_destroyed_on_drop() {
        let menu = OwnedMenu::build(&[
            item(1, "x", Mark::None),
            MenuEntry::Submenu {
                text: "s".into(),
                bitmap: None,
                items: vec![item(2, "y", Mark::None)],
            },
        ])
        .expect("menu");
        let raw = menu.0;
        let sub = read(raw, 1).hSubMenu;
        assert!(is_menu(raw) && is_menu(sub));
        drop(menu);
        assert!(!is_menu(raw));
        // Destroying the root destroys the submenu too.
        assert!(!is_menu(sub));
    }

    #[test]
    fn fr_13_ac1_tree_reads_back() {
        let menu = OwnedMenu::build(&[
            item(1, "a", Mark::Check(true)),
            item(2, "b", Mark::Check(false)),
            MenuEntry::Separator,
            item(3, "r1", Mark::Radio(false)),
            item(4, "r2", Mark::Radio(true)),
            MenuEntry::Submenu {
                text: "sub".into(),
                bitmap: None,
                items: vec![item(5, "c", Mark::None), item(6, "d", Mark::None)],
            },
        ])
        .expect("menu");
        // SAFETY: valid menu handle; only reads.
        assert_eq!(unsafe { GetMenuItemCount(Some(menu.0)) }, 6);
        let i: Vec<_> = (0..6).map(|p| read(menu.0, p)).collect();
        let checked = |n: usize| i[n].fState.0 & MFS_CHECKED.0 != 0;
        let radio = |n: usize| i[n].fType.0 & MFT_RADIOCHECK.0 != 0;
        assert_eq!((i[0].wID, i[1].wID, i[3].wID, i[4].wID), (1, 2, 3, 4));
        assert!(checked(0) && !checked(1) && !radio(0) && !radio(1));
        assert_ne!(i[2].fType.0 & MFT_SEPARATOR.0, 0);
        assert!(radio(3) && radio(4) && !checked(3) && checked(4));
        assert!(i[0].hSubMenu.is_invalid() && !i[5].hSubMenu.is_invalid());
        let sub = i[5].hSubMenu;
        // SAFETY: valid submenu handle; only reads.
        assert_eq!(unsafe { GetMenuItemCount(Some(sub)) }, 2);
        assert_eq!((read(sub, 0).wID, read(sub, 1).wID), (5, 6));
    }

    #[test]
    fn fr_13_ac3_menu_does_not_own_bitmaps() {
        use windows::Win32::Graphics::Gdi::{
            BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, CreateDIBSection, DIB_RGB_COLORS,
            DeleteObject, GetObjectW, HGDIOBJ,
        };
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: 16,
                biHeight: -16,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits = std::ptr::null_mut();
        // SAFETY: valid header; `bits` receives the pixel pointer owned by the bitmap.
        let bmp = unsafe { CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut bits, None, 0) }
            .expect("dib");
        let menu = OwnedMenu::build(&[MenuEntry::Item {
            id: 1,
            text: "x".into(),
            mark: Mark::None,
            bitmap: Some(bmp),
        }])
        .expect("menu");
        assert_eq!(read(menu.0, 0).hbmpItem, bmp);
        drop(menu);
        let mut out = BITMAP::default();
        // SAFETY: `bmp` is still alive; `out` is a BITMAP-sized buffer.
        let n = unsafe {
            GetObjectW(
                HGDIOBJ(bmp.0),
                size_of::<BITMAP>() as i32,
                Some(std::ptr::from_mut(&mut out).cast()),
            )
        };
        assert!(n > 0 && out.bmWidth == 16);
        // SAFETY: owned by the test, deleted once.
        unsafe {
            let _ = DeleteObject(HGDIOBJ(bmp.0));
        }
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
        let menu =
            OwnedMenu::build(&[item(1, "x", Mark::None), MenuEntry::Separator]).expect("menu");
        // SAFETY: valid menu handle; only reads.
        assert_eq!(unsafe { GetMenuItemCount(Some(menu.0)) }, 2);
        assert_ne!(read(menu.0, 1).fType.0 & MFT_SEPARATOR.0, 0);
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
        let menu = OwnedMenu::build(&[
            item(1, "x", Mark::Check(true)),
            item(2, "y", Mark::Check(false)),
        ])
        .expect("menu");
        // SAFETY: valid menu handle; GetMenuState only reads.
        let state = |id| unsafe { GetMenuState(menu.0, id, MF_BYCOMMAND) };
        assert_ne!(state(1) & MF_CHECKED.0, 0);
        assert_eq!(state(2) & MF_CHECKED.0, 0);
    }
}
