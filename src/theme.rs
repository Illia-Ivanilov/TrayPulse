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

/// Icon colour (0xRRGGBB, like `text_color`) for a charging slot: dark green on the light panel,
/// light green otherwise (unknown theme = dark panel).
pub fn charge_color(light: Option<u32>) -> u32 {
    let (r, g, b) = match light {
        Some(0) | None => CHARGE_DARK,
        Some(_) => CHARGE_LIGHT,
    };
    u32::from(r) << 16 | u32::from(g) << 8 | u32::from(b)
}

/// Status colour class of a shape icon; `None` = no value.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[cfg_attr(not(test), allow(dead_code))] // wired in S3C-T8
pub enum Tone {
    #[default]
    None,
    Ok,
    Warn,
    Crit,
    Timer,
}

/// Rising metric (CPU, RAM, GPU): strictly above `crit` is red, strictly above `warn` yellow.
#[cfg_attr(not(test), allow(dead_code))] // wired in S3C-T9
pub fn rising(v: Option<u32>, warn: u32, crit: u32) -> Tone {
    match v {
        None => Tone::None,
        Some(v) if v > crit => Tone::Crit,
        Some(v) if v > warn => Tone::Warn,
        Some(_) => Tone::Ok,
    }
}

/// Falling metric (mouse battery): inclusive thresholds, charging always `Ok`.
#[cfg_attr(not(test), allow(dead_code))] // wired in S3C-T9
pub fn falling(v: Option<u32>, warn: u32, low: u32, charging: bool) -> Tone {
    match v {
        None => Tone::None,
        Some(_) if charging => Tone::Ok,
        Some(v) if v <= low => Tone::Crit,
        Some(v) if v <= warn => Tone::Warn,
        Some(_) => Tone::Ok,
    }
}

/// Fill level 0..=100 of a percentage; no value is 0.
#[cfg_attr(not(test), allow(dead_code))] // wired in S3C-T9
pub fn percent_level(v: Option<u32>) -> u8 {
    v.map_or(0, |v| v.min(100) as u8)
}

/// GPU temperature on the `min..max` scale as 0..=100 (`min < max` is guaranteed by the config).
#[cfg_attr(not(test), allow(dead_code))] // wired in S3C-T9
pub fn gpu_level(t: Option<u32>, min: u32, max: u32) -> u8 {
    let Some(t) = t else { return 0 };
    let span = u64::from(max.saturating_sub(min).max(1));
    let above = u64::from(t.saturating_sub(min));
    ((above * 100 + span / 2) / span).min(100) as u8
}

/// Colours of shape icons for one theme (0xRRGGBB; `track` is 0xAARRGGBB).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(not(test), allow(dead_code))] // wired in S3C-T8
pub struct ShapeColors {
    pub ok: u32,
    pub warn: u32,
    pub crit: u32,
    pub timer: u32,
    pub outline: u32,
    pub track: u32,
    /// RAM contacts.
    pub accent: u32,
}

/// Approved preview values (`examples/dump_icons.rs`).
#[cfg_attr(not(test), allow(dead_code))] // wired in S3C-T8
pub const SHAPES_DARK: ShapeColors = ShapeColors {
    ok: 0x6CCB5F,
    warn: 0xF2C94C,
    crit: 0xFF6B6B,
    timer: 0x60A5FA,
    outline: 0xA6_A6A6,
    track: 0x40FF_FFFF,
    accent: 0xD4A82F,
};
#[cfg_attr(not(test), allow(dead_code))] // wired in S3C-T8
pub const SHAPES_LIGHT: ShapeColors = ShapeColors {
    ok: 0x0F7B0F,
    warn: 0xA06A00,
    crit: 0xC42B1C,
    timer: 0x0F5FB8,
    outline: 0x59_5959,
    track: 0x4000_0000,
    accent: 0xA67C00,
};

/// Shape colours for the theme (unknown = dark) with the user's overrides applied.
#[cfg_attr(not(test), allow(dead_code))] // wired in S3C-T8
pub fn shape_colors(
    light: Option<u32>,
    dark_over: &crate::config::Palette,
    light_over: &crate::config::Palette,
) -> ShapeColors {
    let (mut c, o) = match light {
        Some(0) | None => (SHAPES_DARK, dark_over),
        Some(_) => (SHAPES_LIGHT, light_over),
    };
    c.ok = o.ok.unwrap_or(c.ok);
    c.warn = o.warn.unwrap_or(c.warn);
    c.crit = o.crit.unwrap_or(c.crit);
    c.timer = o.timer.unwrap_or(c.timer);
    c
}

impl ShapeColors {
    /// Fill colour for a tone; no value is the neutral outline grey.
    #[cfg_attr(not(test), allow(dead_code))] // wired in S3C-T8
    pub fn fill(&self, tone: Tone) -> u32 {
        match tone {
            Tone::None => self.outline,
            Tone::Ok => self.ok,
            Tone::Warn => self.warn,
            Tone::Crit => self.crit,
            Tone::Timer => self.timer,
        }
    }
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
    fn fr_7_ac6_charge_color_from_theme() {
        assert_eq!(charge_color(Some(0)), 0x6C_CB_5F);
        assert_eq!(charge_color(Some(1)), 0x0F_7B_0F);
        assert_eq!(charge_color(None), 0x6C_CB_5F);
        for l in [Some(0), Some(1), None] {
            assert_ne!(charge_color(l), text_color(l));
        }
    }

    #[test]
    fn fr_2_ac11_rising_thresholds() {
        for (warn, crit) in [(90, 95), (60, 85), (80, 90)] {
            assert_eq!(rising(Some(warn - 1), warn, crit), Tone::Ok);
            assert_eq!(rising(Some(warn), warn, crit), Tone::Ok);
            assert_eq!(rising(Some(warn + 1), warn, crit), Tone::Warn);
            assert_eq!(rising(Some(crit - 1), warn, crit), Tone::Warn);
            assert_eq!(rising(Some(crit), warn, crit), Tone::Warn);
            assert_eq!(rising(Some(crit + 1), warn, crit), Tone::Crit);
            assert_eq!(rising(None, warn, crit), Tone::None);
        }
    }

    #[test]
    fn fr_2_ac11_falling_thresholds_inclusive_charging_wins() {
        assert_eq!(falling(Some(41), 40, 20, false), Tone::Ok);
        assert_eq!(falling(Some(40), 40, 20, false), Tone::Warn);
        assert_eq!(falling(Some(39), 40, 20, false), Tone::Warn);
        assert_eq!(falling(Some(21), 40, 20, false), Tone::Warn);
        assert_eq!(falling(Some(20), 40, 20, false), Tone::Crit);
        assert_eq!(falling(Some(19), 40, 20, false), Tone::Crit);
        assert_eq!(falling(Some(5), 40, 20, true), Tone::Ok);
        assert_eq!(falling(None, 40, 20, false), Tone::None);
        assert_eq!(falling(None, 40, 20, true), Tone::None);
    }

    #[test]
    fn fr_2_ac11_levels() {
        assert_eq!(percent_level(Some(150)), 100);
        assert_eq!(percent_level(Some(42)), 42);
        assert_eq!(percent_level(None), 0);
        let g = |t| gpu_level(t, 30, 90);
        assert_eq!(g(Some(29)), 0);
        assert_eq!(g(Some(30)), 0);
        assert_eq!(g(Some(60)), 50);
        assert_eq!(g(Some(90)), 100);
        assert_eq!(g(Some(91)), 100);
        assert_eq!(g(None), 0);
        assert_eq!(gpu_level(Some(u32::MAX), 30, 90), 100);
    }

    #[test]
    fn fr_2_ac11_fill_per_tone() {
        let c = SHAPES_DARK;
        assert_eq!(c.fill(Tone::None), c.outline);
        assert_eq!(c.fill(Tone::Ok), c.ok);
        assert_eq!(c.fill(Tone::Warn), c.warn);
        assert_eq!(c.fill(Tone::Crit), c.crit);
        assert_eq!(c.fill(Tone::Timer), c.timer);
    }

    #[test]
    fn fr_2_ac11_overrides_replace_given_fields_for_their_theme() {
        use crate::config::Palette;
        let none = Palette::default();
        assert_eq!(shape_colors(Some(0), &none, &none), SHAPES_DARK);
        assert_eq!(shape_colors(None, &none, &none), SHAPES_DARK);
        assert_eq!(shape_colors(Some(1), &none, &none), SHAPES_LIGHT);
        let o = Palette {
            warn: Some(0x123456),
            timer: Some(0xABCDEF),
            ..Palette::default()
        };
        let d = shape_colors(Some(0), &o, &none);
        assert_eq!(
            d,
            ShapeColors {
                warn: 0x123456,
                timer: 0xABCDEF,
                ..SHAPES_DARK
            }
        );
        assert_eq!(shape_colors(Some(1), &o, &none), SHAPES_LIGHT);
        let l = shape_colors(Some(1), &none, &o);
        assert_eq!(
            (l.warn, l.timer, l.ok),
            (0x123456, 0xABCDEF, SHAPES_LIGHT.ok)
        );
    }

    fn luminance(rgb: u32) -> f64 {
        let ch = |s: u32| {
            let c = f64::from((rgb >> s) & 0xFF) / 255.0;
            if c <= 0.03928 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * ch(16) + 0.7152 * ch(8) + 0.0722 * ch(0)
    }

    fn contrast(a: u32, b: u32) -> f64 {
        let (x, y) = (luminance(a), luminance(b));
        (x.max(y) + 0.05) / (x.min(y) + 0.05)
    }

    #[test]
    fn fr_2_ac11_contrast_against_panel() {
        for (c, bg) in [(SHAPES_DARK, 0x20_2020), (SHAPES_LIGHT, 0xF3_F3F3)] {
            for fg in [c.ok, c.warn, c.crit, c.timer, c.outline] {
                assert!(contrast(fg, bg) >= 3.0, "{fg:06X} on {bg:06X}");
            }
        }
    }

    #[test]
    fn fr_2_ac7_read_light_theme_does_not_panic() {
        assert!(matches!(read_light_theme(), None | Some(0) | Some(1)));
    }
}
