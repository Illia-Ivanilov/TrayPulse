//! Text colour from the Windows light/dark setting.

use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
use windows::core::w;

const WHITE: u32 = 0xFF_FFFF;
const BLACK: u32 = 0x00_0000;

/// Icon text colour (0xRRGGBB): `Some(0)` or `None` (unknown) is white, any other value is black.
#[cfg_attr(not(test), allow(dead_code))] // used from S3-T5
pub fn text_color(light: Option<u32>) -> u32 {
    match light {
        Some(0) | None => WHITE,
        Some(_) => BLACK,
    }
}

/// `SystemUsesLightTheme` (taskbar theme) from the registry; `None` on any error.
/// The value is widely used but undocumented, hence the white-text fallback in `text_color`.
#[cfg_attr(not(test), allow(dead_code))] // used from S3-T5
pub fn read_light_theme() -> Option<u32> {
    let mut data: u32 = 0;
    let mut size = size_of::<u32>() as u32;
    // SAFETY: `data` and `size` outlive the call; `size` is the byte size of `data`.
    let err = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"),
            w!("SystemUsesLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            Some(&mut data as *mut u32 as *mut _),
            Some(&mut size),
        )
    };
    err.is_ok().then_some(data)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fr_2_ac7_text_color_from_theme() {
        assert_eq!(text_color(Some(0)), 0xFF_FFFF);
        assert_eq!(text_color(Some(1)), 0x00_0000);
        assert_eq!(text_color(None), 0xFF_FFFF);
    }

    #[test]
    fn fr_2_ac7_read_light_theme_does_not_panic() {
        assert!(matches!(read_light_theme(), None | Some(0) | Some(1)));
    }
}
