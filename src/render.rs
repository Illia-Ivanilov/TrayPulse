//! Text to icon: pure formatting and sizing. Self-contained (only `std` and `windows`) because
//! it is also compiled into `examples/dump_icons.rs`; no `crate::` imports here.

/// Shown when a source has no value. Kept here (not in `text.rs`) so the example can compile this file alone.
pub const NO_VALUE: &str = "–";

/// Font height as a share of the icon size, in 1/8ths, for one character and for two or more.
const HEIGHT_EIGHTHS_1: i32 = 7;
const HEIGHT_EIGHTHS_N: i32 = 6;
/// With 3 or more characters the glyphs are condensed to `size / WIDTH_DIVISOR` average width.
const WIDTH_DIVISOR: i32 = 3;

// Used from S3-T2 on.
#[cfg_attr(not(test), allow(dead_code))]
pub fn format_value(v: Option<u32>) -> String {
    v.map_or_else(|| NO_VALUE.to_string(), |n| n.to_string())
}

/// Pixel height of the font for `chars` characters in a `size` px icon.
#[cfg_attr(not(test), allow(dead_code))]
pub fn font_height(chars: usize, size: i32) -> i32 {
    let eighths = if chars <= 1 {
        HEIGHT_EIGHTHS_1
    } else {
        HEIGHT_EIGHTHS_N
    };
    (size * eighths / 8).clamp(1, size.max(1))
}

/// `LOGFONTW.lfWidth` for `chars` characters; 0 means the font's default width.
#[cfg_attr(not(test), allow(dead_code))]
pub fn font_width(chars: usize, size: i32) -> i32 {
    if chars >= 3 { size / WIDTH_DIVISOR } else { 0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fr_2_ac1_format_value() {
        for (v, s) in [(0, "0"), (7, "7"), (42, "42"), (99, "99"), (100, "100")] {
            assert_eq!(format_value(Some(v)), s);
        }
        assert_eq!(format_value(None), "–");
    }

    #[test]
    fn fr_2_ac2_font_height() {
        let expected = [
            ((1, 16), 14),
            ((2, 16), 12),
            ((3, 16), 12),
            ((1, 32), 28),
            ((2, 32), 24),
            ((3, 32), 24),
        ];
        for ((chars, size), h) in expected {
            let got = font_height(chars, size);
            assert_eq!(got, h, "chars={chars} size={size}");
            assert!((1..=size).contains(&got));
        }
        for size in [16, 32] {
            assert!(font_height(2, size) <= font_height(1, size));
            assert!(font_height(3, size) <= font_height(2, size));
        }
        for chars in 1..=3 {
            assert!(font_height(chars, 32) > font_height(chars, 16));
        }
        assert_eq!(font_width(2, 16), 0);
        assert_eq!(font_width(3, 16), 5);
    }
}
