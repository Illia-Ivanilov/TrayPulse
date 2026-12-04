//! Text colour from the Windows light/dark setting.

use crate::grids::Paint;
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
pub enum Tone {
    #[default]
    None,
    Ok,
    Warn,
    Crit,
    Timer,
}

/// Rising metric (CPU, RAM, GPU): strictly above `crit` is red, strictly above `warn` yellow.
pub fn rising(v: Option<u32>, warn: u32, crit: u32) -> Tone {
    match v {
        None => Tone::None,
        Some(v) if v > crit => Tone::Crit,
        Some(v) if v > warn => Tone::Warn,
        Some(_) => Tone::Ok,
    }
}

/// Falling metric (mouse battery): inclusive thresholds, charging always `Ok`.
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
pub fn percent_level(v: Option<u32>) -> u8 {
    v.map_or(0, |v| v.min(100) as u8)
}

/// GPU temperature on the `min..max` scale as 0..=100 (`min < max` is guaranteed by the config).
pub fn gpu_level(t: Option<u32>, min: u32, max: u32) -> u8 {
    let Some(t) = t else { return 0 };
    let span = u64::from(max.saturating_sub(min).max(1));
    let above = u64::from(t.saturating_sub(min));
    ((above * 100 + span / 2) / span).min(100) as u8
}

/// Colours of shape icons for one theme (0xRRGGBB; `track` is 0xAARRGGBB).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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
pub const SHAPES_DARK: ShapeColors = ShapeColors {
    ok: 0x6CCB5F,
    warn: 0xF2C94C,
    crit: 0xFF6B6B,
    timer: 0x60A5FA,
    outline: 0xA6_A6A6,
    track: 0x40FF_FFFF,
    accent: 0xD4A82F,
};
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

/// Grid icon colours for one theme (0xRRGGBB), the PRO tables of `assets/icons/TrayPulse grids PRO.txt`.
/// Outline rows: None, Ok, Warn, Crit (digits 1..5); fill rows: Ok, Warn, Crit (`n h d g`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(not(test), allow(dead_code))] // wired in S3D-T7
pub struct GridColors {
    pub outline: [[u32; 5]; 4],
    pub fill: [[u32; 4]; 3],
    pub timer: u32,
    pub grey: u32,
    pub bolt: u32,
}

#[cfg_attr(not(test), allow(dead_code))] // wired in S3D-T7
pub const GRID_DARK: GridColors = GridColors {
    outline: [
        [0xC6C6C6, 0xB7B7B7, 0xA8A8A8, 0x8B8B8B, 0x6D6D6D],
        [0xA7CEB0, 0x8FC09A, 0x77B385, 0x62946E, 0x4D7456],
        [0xDCCEA3, 0xD2C18B, 0xC9B472, 0xA6955E, 0x83754A],
        [0xDBADAB, 0xD29795, 0xC8817E, 0xA56A68, 0x825452],
    ],
    fill: [
        [0x3CC15A, 0x7AD58F, 0x319E4A, 0x57CA71],
        [0xF2C230, 0xF6D672, 0xC69F27, 0xF4CB4D],
        [0xF0524A, 0xF58984, 0xC5433D, 0xF26A63],
    ],
    timer: 0x4DA3FF,
    grey: 0xA8A8A8,
    bolt: 0xF2F2F2,
};

#[cfg_attr(not(test), allow(dead_code))] // wired in S3D-T7
pub const GRID_LIGHT: GridColors = GridColors {
    outline: [
        [0x9C9C9C, 0x818181, 0x666666, 0x545454, 0x424242],
        [0x8BAE94, 0x6B9878, 0x4C825B, 0x3F6B4B, 0x31553B],
        [0xBCAD7E, 0xAA975B, 0x988138, 0x7D6A2E, 0x635424],
        [0xBD8F8D, 0xAC716F, 0x9A5350, 0x7F4442, 0x643634],
    ],
    fill: [
        [0x2DA44E, 0x70C187, 0x258640, 0x4AB167],
        [0xD4A200, 0xE2C052, 0xAE8500, 0xDAAF24],
        [0xD93B35, 0xE57A76, 0xB2302B, 0xDE5651],
    ],
    timer: 0x1F6FD1,
    grey: 0x666666,
    bolt: 0x1F1F1F,
};

/// Per-channel mix `a*(1-t) + b*t`, rounded half to even like Python's `round`.
#[cfg_attr(not(test), allow(dead_code))] // wired in S3D-T7
pub fn mix(a: u32, b: u32, t: f64) -> u32 {
    let ch = |s: u32| {
        let (x, y) = (f64::from((a >> s) & 0xFF), f64::from((b >> s) & 0xFF));
        ((x * (1.0 - t) + y * t).round_ties_even() as u32) << s
    };
    ch(16) | ch(8) | ch(0)
}

/// Outline 1..5 and fill `n h d g` derived from the fill colour `n` (the script's formulas).
#[cfg_attr(not(test), allow(dead_code))] // wired in S3D-T7
pub fn derive(n: u32, none: [u32; 5]) -> ([u32; 5], [u32; 4]) {
    (
        none.map(|g| mix(g, n, 0.3)),
        [
            n,
            mix(n, WHITE, 0.35),
            mix(n, BLACK, 0.2),
            mix(n, WHITE, 0.15),
        ],
    )
}

impl GridColors {
    /// Paint for a tone. Shaded: the table row; Flat: one line colour, one fill colour.
    #[cfg_attr(not(test), allow(dead_code))] // wired in S3D-T7
    pub fn paint(&self, tone: Tone, flat: bool) -> Paint {
        let bolt = self.bolt;
        let n = match tone {
            Tone::None => None,
            Tone::Ok => Some(self.fill[0][0]),
            Tone::Warn => Some(self.fill[1][0]),
            Tone::Crit => Some(self.fill[2][0]),
            Tone::Timer => Some(self.timer),
        };
        if flat {
            let line = n.map_or(self.grey, |n| mix(self.grey, n, 0.25));
            return Paint {
                outline: [line; 5],
                fill: n.map(|n| [n; 4]),
                bolt,
            };
        }
        let (outline, fill) = match tone {
            Tone::None => (self.outline[0], None),
            Tone::Ok => (self.outline[1], Some(self.fill[0])),
            Tone::Warn => (self.outline[2], Some(self.fill[1])),
            Tone::Crit => (self.outline[3], Some(self.fill[2])),
            Tone::Timer => {
                let (o, f) = derive(self.timer, self.outline[0]);
                (o, Some(f))
            }
        };
        Paint {
            outline,
            fill,
            bolt,
        }
    }
}

/// Grid colours for the theme (unknown = dark); an override of `ok` / `warn` / `crit` sets fill `n`
/// and derives the other eight colours of that status, `timer` replaces the timer colour.
#[cfg_attr(not(test), allow(dead_code))] // wired in S3D-T7
pub fn grid_colors(
    light: Option<u32>,
    dark_over: &crate::config::Palette,
    light_over: &crate::config::Palette,
) -> GridColors {
    let (mut c, o) = match light {
        Some(0) | None => (GRID_DARK, dark_over),
        Some(_) => (GRID_LIGHT, light_over),
    };
    for (i, v) in [o.ok, o.warn, o.crit].into_iter().enumerate() {
        if let Some(n) = v {
            (c.outline[i + 1], c.fill[i]) = derive(n, c.outline[0]);
        }
    }
    c.timer = o.timer.unwrap_or(c.timer);
    c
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

    /// Hex colours `#RRGGBB` of one line of the PRO header (1-based line number).
    fn header_hex(line: usize) -> Vec<u32> {
        crate::grids::PRO
            .lines()
            .nth(line - 1)
            .expect("header line")
            .split('#')
            .skip(1)
            .map(|s| u32::from_str_radix(&s[..6], 16).expect("hex"))
            .collect()
    }

    #[test]
    fn fr_2_ac11_grid_tables_equal_the_pro_header() {
        for (c, first) in [(GRID_DARK, 22), (GRID_LIGHT, 29)] {
            assert_eq!(header_hex(first), c.outline[0]);
            for s in 1..4 {
                let row = header_hex(first + s);
                assert_eq!(row[..5], c.outline[s]);
                assert_eq!(row[5..], c.fill[s - 1]);
            }
        }
    }

    #[test]
    fn fr_2_ac11_mix_rounds_half_to_even() {
        assert_eq!(mix(0xA8A8A8, 0x3CC15A, 0.25), 0x8DAE94);
        assert_eq!(mix(0x123456, 0xFEDCBA, 0.0), 0x123456);
        assert_eq!(mix(0x123456, 0xFEDCBA, 1.0), 0xFEDCBA);
    }

    #[test]
    fn fr_2_ac11_derive_matches_the_script_blue_table() {
        let (o, f) = derive(0x4DA3FF, GRID_DARK.outline[0]);
        assert_eq!(o, [0xA2BCD7, 0x97B1CD, 0x8DA6C2, 0x7892AE, 0x637D99]);
        assert_eq!(f, [0x4DA3FF, 0x8BC3FF, 0x3E82CC, 0x68B1FF]);
        let (o, f) = derive(0x1F6FD1, GRID_LIGHT.outline[0]);
        assert_eq!(o, [0x768EAC, 0x647C99, 0x516986, 0x445C7A, 0x37506D]);
        assert_eq!(f, [0x1F6FD1, 0x6DA1E1, 0x1959A7, 0x4185D8]);
    }

    #[test]
    fn fr_2_ac11_paint_shaded_and_flat() {
        let c = GRID_DARK;
        let p = c.paint(Tone::None, false);
        assert_eq!((p.outline, p.fill, p.bolt), (c.outline[0], None, c.bolt));
        let p = c.paint(Tone::Warn, false);
        assert_eq!((p.outline, p.fill), (c.outline[2], Some(c.fill[1])));
        let (o, f) = derive(c.timer, c.outline[0]);
        let p = c.paint(Tone::Timer, false);
        assert_eq!((p.outline, p.fill), (o, Some(f)));
        let p = c.paint(Tone::Timer, true);
        assert_eq!(p.outline, [mix(c.grey, c.timer, 0.25); 5]);
        assert_eq!(p.fill, Some([c.timer; 4]));
        let p = c.paint(Tone::Crit, true);
        assert_eq!(p.fill, Some([c.fill[2][0]; 4]));
        assert_eq!(p.outline, [mix(c.grey, c.fill[2][0], 0.25); 5]);
        let p = c.paint(Tone::None, true);
        assert_eq!((p.outline, p.fill), ([c.grey; 5], None));
    }

    #[test]
    fn fr_2_ac11_grid_colors_without_overrides_are_the_pro_tables() {
        use crate::config::Palette;
        let n = Palette::default();
        assert_eq!(grid_colors(Some(0), &n, &n), GRID_DARK);
        assert_eq!(grid_colors(None, &n, &n), GRID_DARK);
        assert_eq!(grid_colors(Some(1), &n, &n), GRID_LIGHT);
    }

    #[test]
    fn fr_2_ac11_grid_overrides_change_only_their_status_and_theme() {
        use crate::config::Palette;
        let none = Palette::default();
        let o = Palette {
            ok: Some(0x123456),
            ..Palette::default()
        };
        let d = grid_colors(Some(0), &o, &none);
        let (outline, fill) = derive(0x123456, GRID_DARK.outline[0]);
        let mut want = GRID_DARK;
        (want.outline[1], want.fill[0]) = (outline, fill);
        assert_eq!(d, want);
        assert_eq!(grid_colors(Some(1), &o, &none), GRID_LIGHT);
        assert_eq!(grid_colors(Some(1), &none, &o).fill[0][0], 0x123456);
        let t = Palette {
            timer: Some(0xABCDEF),
            ..Palette::default()
        };
        let d = grid_colors(Some(0), &t, &none);
        assert_eq!(
            d,
            GridColors {
                timer: 0xABCDEF,
                ..GRID_DARK
            }
        );
    }

    #[test]
    fn fr_2_ac7_read_light_theme_does_not_panic() {
        assert!(matches!(read_light_theme(), None | Some(0) | Some(1)));
    }
}
