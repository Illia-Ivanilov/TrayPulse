//! Text colour from the Windows light/dark setting.

use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
use windows::core::w;

const WHITE: u32 = 0xFF_FFFF;
const BLACK: u32 = 0x00_0000;

/// Icon text colour (0xRRGGBB): `Some(0)` or `None` (unknown) is white, any other value is black.
pub fn text_color(light: Option<u32>) -> u32 {
    match light {
        Some(0) | None => WHITE,
        Some(_) => BLACK,
    }
}

/// Charging digits, RGB triples (Q1); settings arrive at stage 8.
const CHARGE_DARK: (u8, u8, u8) = (0x6C, 0xCB, 0x5F);
const CHARGE_LIGHT: (u8, u8, u8) = (0x0F, 0x7B, 0x0F);

/// GDI `COLORREF` (0x00BBGGRR) from RGB. Icons take 0xRRGGBB, see `charge_color`.
#[cfg_attr(not(test), allow(dead_code))]
pub const fn rgb_to_colorref(r: u8, g: u8, b: u8) -> u32 {
    (b as u32) << 16 | (g as u32) << 8 | r as u32
}

/// Icon colour (0xRRGGBB, like `text_color`) for a charging slot: dark green on the light panel,
/// light green otherwise (unknown theme = dark panel).
pub fn charge_color(light: Option<u32>) -> u32 {
    let (r, g, b) = match light {
        Some(0) | None => CHARGE_DARK,
        Some(_) => CHARGE_LIGHT,
    };
    u32::from(r) << 16 | u32::from(g) << 8 | u32::from(b)
}

/// `SystemUsesLightTheme` (taskbar theme) from the registry; `None` on any error.
/// The value is widely used but undocumented, hence the white-text fallback in `text_color`.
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
    fn fr_7_ac6_rgb_to_colorref() {
        assert_eq!(rgb_to_colorref(0x6C, 0xCB, 0x5F), 0x005F_CB6C);
        assert_eq!(rgb_to_colorref(0x0F, 0x7B, 0x0F), 0x000F_7B0F);
        assert_eq!(rgb_to_colorref(1, 2, 3), 0x0003_0201);
    }

    #[test]
    fn fr_7_ac6_charge_color_from_theme() {
        assert_eq!(charge_color(Some(0)), 0x6C_CB_5F);
        assert_eq!(charge_color(Some(1)), 0x0F_7B_0F);
        assert_eq!(charge_color(None), 0x6C_CB_5F);
        for l in [Some(0), Some(1), None] {
            assert_ne!(charge_color(l), text_color(l));
        }
    }

    #[test]
    fn fr_2_ac7_read_light_theme_does_not_panic() {
        assert!(matches!(read_light_theme(), None | Some(0) | Some(1)));
    }
}
