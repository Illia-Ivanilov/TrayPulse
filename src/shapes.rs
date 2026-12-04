//! Shape icons: a metric silhouette that fills bottom-up. Pure and self-contained (only `std`)
//! because it is also compiled into `examples/dump_icons.rs`.
//!
//! Small sizes use text pictures (`#` outline, `o` inside, `.` empty) filled by whole rows;
//! from 24 px the shape is drawn by code for the exact size. Nothing is ever scaled.

/// Smallest icon size that has a picture.
pub const MIN_SIZE: u32 = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Cpu,
    Ram,
    Gpu,
    Mouse,
    Timer,
}

/// Colours of one icon. `fill`, `outline` and `accent` are 0xRRGGBB; `track` is 0xAARRGGBB
/// (the empty part of the silhouette, semi-transparent so it follows the panel).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Style {
    pub fill: u32,
    pub outline: u32,
    pub track: u32,
    /// RAM contacts.
    pub accent: u32,
    /// Mouse on the dock: a bolt over the fill (vector sizes only).
    pub charging: bool,
}

/// A text picture of one icon at one size.
pub struct Art {
    pub rows: &'static [&'static str],
    /// Inner rows that are filled even at level 0 (the thermometer bulb).
    pub base: usize,
}

const CPU_16: Art = Art {
    base: 0,
    rows: &[
        "................",
        "....#.#..#.#....",
        "....#.#..#.#....",
        "...##########...",
        ".###oooooooo###.",
        "...#oooooooo#...",
        ".###oooooooo###.",
        "...#oooooooo#...",
        "...#oooooooo#...",
        ".###oooooooo###.",
        "...#oooooooo#...",
        ".###oooooooo###.",
        "...##########...",
        "....#.#..#.#....",
        "....#.#..#.#....",
        "................",
    ],
};

const RAM_16: Art = Art {
    base: 0,
    rows: &[
        "................",
        "................",
        "................",
        ".##############.",
        ".#oooooooooooo#.",
        ".#oooooooooooo#.",
        ".#oooooooooooo#.",
        ".#oooooooooooo#.",
        ".#oooooooooooo#.",
        ".#oooooooooooo#.",
        ".##############.",
        "...#.#.#..#.#.#.",
        "................",
        "................",
        "................",
        "................",
    ],
};

const GPU_16: Art = Art {
    base: 4,
    rows: &[
        "................",
        "......####......",
        "......#oo#......",
        "......#oo#......",
        "......#oo#......",
        "......#oo#......",
        "......#oo#......",
        "......#oo#......",
        "......#oo#......",
        "....###oo###....",
        "....#oooooo#....",
        "....#oooooo#....",
        "....#oooooo#....",
        ".....#oooo#.....",
        "......####......",
        "................",
    ],
};

const MOUSE_16: Art = Art {
    base: 0,
    rows: &[
        "................",
        ".....######.....",
        "....#oooooo#....",
        "....#oooooo#....",
        "....#oooooo#....",
        "....########....",
        "....#oooooo#....",
        "....#oooooo#....",
        "....#oooooo#....",
        "....#oooooo#....",
        "....#oooooo#....",
        "....#oooooo#....",
        "....#oooooo#....",
        "....#oooooo#....",
        ".....######.....",
        "................",
    ],
};

/// Ring of radius 6, 2 px thick; every `o` is a ring cell, lit by the arc.
const TIMER_16: Art = Art {
    base: 0,
    rows: &[
        "................",
        "................",
        "......oooo......",
        "....oooooooo....",
        "...ooo....ooo...",
        "...oo......oo...",
        "..oo........oo..",
        "..oo........oo..",
        "..oo........oo..",
        "..oo........oo..",
        "...oo......oo...",
        "...ooo....ooo...",
        "....oooooooo....",
        "......oooo......",
        "................",
        "................",
    ],
};

const CPU_20: Art = Art {
    base: 0,
    rows: &[
        "....................",
        "....................",
        ".....#..#..#..#.....",
        ".....#..#..#..#.....",
        "....############....",
        "..###oooooooooo###..",
        "....#oooooooooo#....",
        "....#oooooooooo#....",
        "..###oooooooooo###..",
        "....#oooooooooo#....",
        "....#oooooooooo#....",
        "..###oooooooooo###..",
        "....#oooooooooo#....",
        "....#oooooooooo#....",
        "..###oooooooooo###..",
        "....############....",
        ".....#..#..#..#.....",
        ".....#..#..#..#.....",
        "....................",
        "....................",
    ],
};

const RAM_20: Art = Art {
    base: 0,
    rows: &[
        "....................",
        "....................",
        "....................",
        "....................",
        ".##################.",
        ".#oooooooooooooooo#.",
        ".#oooooooooooooooo#.",
        ".#oooooooooooooooo#.",
        ".#oooooooooooooooo#.",
        ".#oooooooooooooooo#.",
        ".#oooooooooooooooo#.",
        ".#oooooooooooooooo#.",
        ".#oooooooooooooooo#.",
        ".##################.",
        "...#.#.#....#.#.#...",
        "...#.#.#....#.#.#...",
        "....................",
        "....................",
        "....................",
        "....................",
    ],
};

const GPU_20: Art = Art {
    base: 4,
    rows: &[
        "....................",
        "........####........",
        "........#oo#........",
        "........#oo#........",
        "........#oo#........",
        "........#oo#........",
        "........#oo#........",
        "........#oo#........",
        "........#oo#........",
        "........#oo#........",
        "........#oo#........",
        ".....####oo####.....",
        ".....#oooooooo#.....",
        ".....#oooooooo#.....",
        ".....#oooooooo#.....",
        "......#oooooo#......",
        ".......######.......",
        "....................",
        "....................",
        "....................",
    ],
};

const MOUSE_20: Art = Art {
    base: 0,
    rows: &[
        "....................",
        ".......######.......",
        "......#oooooo#......",
        ".....#oooooooo#.....",
        ".....#oooooooo#.....",
        ".....#oooooooo#.....",
        ".....##########.....",
        ".....#oooooooo#.....",
        ".....#oooooooo#.....",
        ".....#oooooooo#.....",
        ".....#oooooooo#.....",
        ".....#oooooooo#.....",
        ".....#oooooooo#.....",
        ".....#oooooooo#.....",
        ".....#oooooooo#.....",
        ".....#oooooooo#.....",
        ".....#oooooooo#.....",
        "......#oooooo#......",
        ".......######.......",
        "....................",
    ],
};

const TIMER_20: Art = Art {
    base: 0,
    rows: &[
        "....................",
        "....................",
        ".......oooooo.......",
        ".....oooooooooo.....",
        "....oooo....oooo....",
        "...ooo........ooo...",
        "...oo..........oo...",
        "..ooo..........ooo..",
        "..oo............oo..",
        "..oo............oo..",
        "..oo............oo..",
        "..oo............oo..",
        "..ooo..........ooo..",
        "...oo..........oo...",
        "...ooo........ooo...",
        "....oooo....oooo....",
        ".....oooooooooo.....",
        ".......oooooo.......",
        "....................",
        "....................",
    ],
};

/// Picture for `kind` at a picture size (16 or 20); `None` for any other size.
pub fn art(kind: Kind, size: u32) -> Option<&'static Art> {
    Some(match (size, kind) {
        (16, Kind::Cpu) => &CPU_16,
        (16, Kind::Ram) => &RAM_16,
        (16, Kind::Gpu) => &GPU_16,
        (16, Kind::Mouse) => &MOUSE_16,
        (16, Kind::Timer) => &TIMER_16,
        (20, Kind::Cpu) => &CPU_20,
        (20, Kind::Ram) => &RAM_20,
        (20, Kind::Gpu) => &GPU_20,
        (20, Kind::Mouse) => &MOUSE_20,
        (20, Kind::Timer) => &TIMER_20,
        _ => return None,
    })
}

/// Number of inner rows of a picture (rows with at least one `o`).
pub fn inner_rows(a: &Art) -> usize {
    a.rows.iter().filter(|r| r.contains('o')).count()
}

/// Whole inner rows lit at `level` (0–100): `round(base + level × (N − base))`.
pub fn filled_rows(a: &Art, level: u8) -> usize {
    let n = inner_rows(a);
    let level = usize::from(level.min(100));
    (a.base * 100 + level * (n - a.base) + 50) / 100
}

fn opaque(rgb: u32) -> u32 {
    0xFF00_0000 | (rgb & 0x00FF_FFFF)
}

/// Clockwise turns (0..1) from 12 o'clock of the cell (x, y) around the centre of a `side` square.
fn turns(x: usize, y: usize, side: usize) -> f64 {
    let c = side as f64 / 2.0;
    let (dx, dy) = (x as f64 + 0.5 - c, y as f64 + 0.5 - c);
    let t = dx.atan2(-dy) / std::f64::consts::TAU;
    if t < 0.0 { t + 1.0 } else { t }
}

/// The picture of `kind` for a canvas of `size` (16–23), centred by whole pixels.
/// `None` when no picture exists for that size.
pub fn shape_picture(kind: Kind, level: u8, size: u32, style: &Style) -> Option<Vec<u32>> {
    if size < MIN_SIZE {
        return None;
    }
    // 24 and above only through the preview, which shows the 20 px picture centred.
    let ps = if size >= 20 { 20 } else { 16 };
    let a = art(kind, ps)?;
    let side = size as usize;
    let off = (size - ps) as usize / 2;
    let mut out = vec![0u32; side * side];
    let inner = inner_rows(a);
    let lit_from = inner - filled_rows(a, level);
    let mut inner_idx = 0;
    for (y, row) in a.rows.iter().enumerate() {
        let has_inner = row.contains('o');
        let lit_row = has_inner && inner_idx >= lit_from;
        if has_inner {
            inner_idx += 1;
        }
        for (x, ch) in row.bytes().enumerate() {
            out[(y + off) * side + x + off] = match ch {
                b'#' => opaque(style.outline),
                b'o' if kind == Kind::Timer => {
                    if turns(x, y, ps as usize) < f64::from(level.min(100)) / 100.0 {
                        opaque(style.fill)
                    } else {
                        style.track
                    }
                }
                b'o' if lit_row => opaque(style.fill),
                b'o' => style.track,
                _ => 0,
            };
        }
    }
    Some(out)
}

/// Pixels (ARGB, straight alpha, row-major `size`×`size`) of `kind` filled to `level` (0–100).
/// `None` below `MIN_SIZE`.
pub fn shape(kind: Kind, level: u8, size: u32, style: &Style) -> Option<Vec<u32>> {
    if size < MIN_SIZE {
        return None;
    }
    shape_picture(kind, level, size, style)
}

#[cfg(test)]
mod tests {
    use super::*;

    const KINDS: [Kind; 5] = [Kind::Cpu, Kind::Ram, Kind::Gpu, Kind::Mouse, Kind::Timer];
    const STYLE: Style = Style {
        fill: 0x11_2233,
        outline: 0xFF_FFFF,
        track: 0x40FF_FFFF,
        accent: 0xD4_A82F,
        charging: false,
    };

    fn all_art() -> Vec<(Kind, u32, &'static Art)> {
        let mut v = Vec::new();
        for size in [16, 20] {
            for k in KINDS {
                if let Some(a) = art(k, size) {
                    v.push((k, size, a));
                }
            }
        }
        v
    }

    #[test]
    fn fr_2_ac10_pictures_have_size_and_known_chars() {
        let list = all_art();
        assert_eq!(list.len(), 10);
        for (k, size, a) in list {
            assert_eq!(a.rows.len(), size as usize, "{k:?} {size} height");
            for r in a.rows {
                assert_eq!(r.chars().count(), size as usize, "{k:?} {size} row {r}");
                assert!(r.chars().all(|c| "#o.".contains(c)), "{k:?} {size} {r}");
            }
        }
    }

    #[test]
    fn fr_2_ac10_inner_rows_not_empty_and_base_fits() {
        for (k, size, a) in all_art() {
            assert!(inner_rows(a) > a.base, "{k:?} {size}");
            // Every inner row of the body has at least one `o`; the ring has no `#` at all.
            assert!(a.rows.iter().any(|r| r.contains('o')), "{k:?} {size}");
            if k == Kind::Timer {
                assert!(a.rows.iter().all(|r| !r.contains('#')));
            }
        }
    }

    #[test]
    fn fr_2_ac10_filled_rows_grow_monotonically() {
        for (k, size, a) in all_art() {
            let n = inner_rows(a);
            let mut prev = 0;
            for level in 0..=100u8 {
                let f = filled_rows(a, level);
                assert!(f >= prev, "{k:?} {size} level {level}");
                assert!(f <= n);
                prev = f;
            }
            assert_eq!(filled_rows(a, 0), a.base, "{k:?} {size}");
            assert_eq!(filled_rows(a, 100), n, "{k:?} {size}");
        }
    }

    #[test]
    fn fr_2_ac10_picture_pixels_are_opaque_or_the_track() {
        for k in KINDS {
            for level in [0, 33, 100] {
                let px = shape(k, level, 16, &STYLE).expect("16");
                assert_eq!(px.len(), 256);
                assert!(
                    px.iter()
                        .all(|&p| p == 0 || p == STYLE.track || p >> 24 == 0xFF),
                    "{k:?} {level}"
                );
            }
        }
    }

    #[test]
    fn fr_2_ac10_fill_rises_from_the_bottom() {
        // CPU 16 px: 8 inner rows, level 50 lights the lower four.
        let px = shape(Kind::Cpu, 50, 16, &STYLE).expect("16");
        let fill = 0xFF00_0000 | STYLE.fill;
        let lit_rows: Vec<usize> = (0..16).filter(|&y| px[y * 16 + 6] == fill).collect();
        assert_eq!(lit_rows, vec![8, 9, 10, 11]);
    }

    #[test]
    fn fr_2_ac10_below_the_smallest_size_is_none() {
        assert!(shape(Kind::Cpu, 50, 15, &STYLE).is_none());
    }

    #[test]
    fn fr_2_ac10_timer_arc_is_clockwise_from_twelve() {
        let fill = 0xFF00_0000 | STYLE.fill;
        let at = |level: u8, x: usize, y: usize| {
            shape(Kind::Timer, level, 16, &STYLE).expect("16")[y * 16 + x]
        };
        // level 25 = up to 3 o'clock: the top-right ring cell is lit, the left one is not.
        assert_eq!(at(25, 9, 2), fill);
        assert_ne!(at(25, 2, 8), fill);
        // level 100 lights every ring cell.
        assert_eq!(at(100, 2, 8), fill);
        assert_eq!(at(0, 9, 2), STYLE.track);
    }

    #[test]
    fn fr_2_ac10_odd_sizes_centre_the_picture_by_whole_pixels() {
        for (size, pic) in [(18u32, 16u32), (19, 16), (21, 20), (23, 20)] {
            let off = ((size - pic) / 2) as usize;
            let big = shape(Kind::Cpu, 100, size, &STYLE).expect("size");
            let small = shape(Kind::Cpu, 100, pic, &STYLE).expect("pic");
            let side = size as usize;
            assert_eq!(big.len(), side * side);
            for y in 0..pic as usize {
                for x in 0..pic as usize {
                    assert_eq!(big[(y + off) * side + x + off], small[y * pic as usize + x]);
                }
            }
        }
    }
}
