//! Shape icons: a metric silhouette that fills bottom-up. Pure and self-contained (only `std`)
//! because it is also compiled into `examples/dump_icons.rs`.
//!
//! Small sizes use text pictures (`#` outline, `o` inside, `.` empty, `c` accent such as the
//! RAM contacts) filled by whole rows; from 24 px the shape is drawn by code for the exact
//! size. The timer ring has no picture and is always drawn by code. Nothing is ever scaled.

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
    /// Mouse on the dock: a bolt over the fill (pixel picture at 16/20, vector from 24).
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
        "...c.c.c..c.c.c.",
        "...c.c.c..c.c.c.",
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
        "...c.c.c....c.c.c...",
        "...c.c.c....c.c.c...",
        "....................",
        "....................",
        "....................",
        "....................",
    ],
};

const GPU_20: Art = Art {
    base: 8,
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
        ".......##oo##.......",
        "......#oooooo#......",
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

/// Bolt of the charging mouse in the pictures (4×5, placed inside the body).
const BOLT_PIC: [&str; 5] = ["..##", ".##.", "####", ".##.", "##.."];

/// Picture for `kind` at a picture size (16 or 20); `None` for any other size.
pub fn art(kind: Kind, size: u32) -> Option<&'static Art> {
    Some(match (size, kind) {
        (16, Kind::Cpu) => &CPU_16,
        (16, Kind::Ram) => &RAM_16,
        (16, Kind::Gpu) => &GPU_16,
        (16, Kind::Mouse) => &MOUSE_16,
        (20, Kind::Cpu) => &CPU_20,
        (20, Kind::Ram) => &RAM_20,
        (20, Kind::Gpu) => &GPU_20,
        (20, Kind::Mouse) => &MOUSE_20,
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

/// The part of `level` that changes pixels at `size`: lit rows of the picture for sizes 16-23
/// (not the ring), the level itself otherwise. Equal steps give equal pixels (redraw key).
pub fn step(kind: Kind, level: u8, size: u32) -> u8 {
    let level = level.min(100);
    if kind == Kind::Timer || !(MIN_SIZE..VECTOR_MIN_SIZE).contains(&size) {
        return level;
    }
    let ps = if size >= 20 { 20 } else { 16 };
    art(kind, ps).map_or(level, |a| filled_rows(a, level) as u8)
}

fn opaque(rgb: u32) -> u32 {
    0xFF00_0000 | (rgb & 0x00FF_FFFF)
}

/// The picture of `kind` for a canvas of `size` (16–23), centred by whole pixels.
/// `None` when no picture exists for that size.
pub fn shape_picture(kind: Kind, level: u8, size: u32, style: &Style) -> Option<Vec<u32>> {
    if size < MIN_SIZE {
        return None;
    }
    // The ring has no picture: its arc is anti-aliased at every size (smooth on arcs, unlike text).
    if kind == Kind::Timer {
        return Some(vector(kind, level.min(100), size, style));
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
                b'c' => opaque(style.accent),
                b'o' if lit_row => opaque(style.fill),
                b'o' => style.track,
                _ => 0,
            };
        }
    }
    if kind == Kind::Mouse && style.charging {
        // A pixel bolt in the lower half of the body tells the dock apart from the plain mouse.
        let (bx, by) = if ps == 16 { (6, 8) } else { (8, 10) };
        for (dy, row) in BOLT_PIC.iter().enumerate() {
            for (dx, ch) in row.bytes().enumerate() {
                if ch == b'#' {
                    out[(by + dy + off) * side + bx + dx + off] = opaque(style.outline);
                }
            }
        }
    }
    Some(out)
}

// ---------------------------------------------------------------------------------------------
// Vector drawing (24 px and above)
//
// Shapes are designed on a 32-unit square and sampled at the pixel centres of the exact icon size
// (`k` = pixels per unit). Every layer is a signed distance `d` (negative inside), its coverage is
// `clamp(0.5 - d·k, 0, 1)`, layers are composited "over" in straight alpha.

/// Outline width in units: 6 % of the icon, never thinner than one pixel.
const OUTLINE_FRAC: f32 = 0.06;
const UNITS: f32 = 32.0;

/// Smallest size drawn by code; below it the pictures are used.
pub const VECTOR_MIN_SIZE: u32 = 24;

struct Ctx<'a> {
    k: f32,
    /// Outline width in units.
    w: f32,
    size: u32,
    level: u8,
    style: &'a Style,
    /// Pixel centre in units.
    x: f32,
    y: f32,
}

impl Ctx<'_> {
    fn cov(&self, d: f32) -> f32 {
        (0.5 - d * self.k).clamp(0.0, 1.0)
    }

    /// Track under the fill, then the fill rising from `ybot` to `ytop0` (units) with the level.
    /// `always` keeps the part below the level-0 waterline lit (the thermometer bulb).
    fn fill(&self, acc: &mut Acc, region: f32, ytop0: f32, ybot: f32, always: bool) {
        let c = self.cov(region);
        acc.add(
            self.style.track,
            f32::from((self.style.track >> 24) as u8) / 255.0 * c,
        );
        if self.level == 0 && !always {
            return;
        }
        let ytop = ybot + (ytop0 - ybot) * f32::from(self.level.min(100)) / 100.0;
        let up = if self.level >= 100 {
            1.0
        } else {
            self.cov(ytop - self.y)
        };
        acc.add(self.style.fill, c * up);
    }

    fn outline(&self, acc: &mut Acc, d: f32) {
        acc.add(self.style.outline, self.cov(d));
    }
}

/// Straight-alpha accumulator (0xAARRGGBB).
struct Acc(u32);

impl Acc {
    /// Puts `rgb` (the top byte is ignored) over the pixel with opacity `a` (0–1).
    fn add(&mut self, rgb: u32, a: f32) {
        if a <= 0.0 {
            return;
        }
        let da = (self.0 >> 24) as f32 / 255.0;
        let oa = a + da * (1.0 - a);
        let ch = |shift: u32| {
            let s = ((rgb >> shift) & 0xFF) as f32;
            let d = ((self.0 >> shift) & 0xFF) as f32;
            (((s * a + d * da * (1.0 - a)) / oa) + 0.5) as u32
        };
        let alpha = (oa * 255.0 + 0.5) as u32;
        self.0 = alpha << 24 | ch(16) << 16 | ch(8) << 8 | ch(0);
    }
}

/// Rounded box of half size (`hx`, `hy`) and corner radius `r` around the origin.
fn rbox(px: f32, py: f32, hx: f32, hy: f32, r: f32) -> f32 {
    let (qx, qy) = (px.abs() - hx + r, py.abs() - hy + r);
    qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r
}

fn cpu(c: &Ctx, acc: &mut Acc) {
    let (x, y) = (c.x - 16.0, c.y - 16.0);
    let body = rbox(x, y, 9.0, 9.0, 2.5);
    let n = if c.size >= 40 { 5 } else { 4 };
    let step = 12.0 / (n - 1) as f32;
    // Die: a square with a cut corner (the key), the fill rises inside it.
    let w2 = c.w * 0.6;
    let die =
        rbox(x, y, 5.0, 5.0, 0.8).max((-10.0 + 3.0 - (x + y)) * std::f32::consts::FRAC_1_SQRT_2);
    c.fill(acc, die + w2, 16.0 - 5.0 + w2, 16.0 + 5.0 - w2, false);
    let mut ol = body.max(-body - c.w).min(die.max(-die - w2));
    for i in 0..n {
        let t = (i as f32 - (n - 1) as f32 / 2.0) * step;
        ol = ol.min(rbox(x - t, y.abs() - 10.0, 0.9, 2.0, 0.4));
        ol = ol.min(rbox(x.abs() - 10.0, y - t, 2.0, 0.9, 0.4));
    }
    c.outline(acc, ol);
}

fn ram(c: &Ctx, acc: &mut Acc) {
    let (x, y) = (c.x - 16.0, c.y - 14.0);
    // Board with the key notch cut out of the bottom edge.
    let notch = rbox(x - 1.0, y - 6.5, 1.0, 1.6, 0.4);
    let board = rbox(x, y, 13.0, 6.5, 1.5).max(-notch);
    // Four chips: the fill rises inside them.
    let mut chips = f32::MAX;
    for i in 0..4 {
        chips = chips.min(rbox(x - (-8.7 + i as f32 * 5.8), y, 2.1, 3.5, 0.8));
    }
    c.fill(acc, chips, 14.0 - 3.5, 14.0 + 3.5, false);
    c.outline(acc, board.max(-board - c.w));
    // Gold contacts under the board, two groups around the notch.
    let mut pads = f32::MAX;
    for cx in [-9.5, -6.3, -3.1, 5.0, 8.2, 11.4] {
        pads = pads.min(rbox(x - cx, y - 8.0, 1.0, 1.75, 0.3));
    }
    acc.add(c.style.accent, c.cov(pads));
}

fn gpu(c: &Ctx, acc: &mut Acc) {
    // Scale ticks on the right need room, so the thermometer moves left a little.
    let ticks = c.size >= 32;
    let (x, y) = (c.x - if ticks { 13.5 } else { 16.0 }, c.y);
    let stem = rbox(x, y - 12.5, 3.4, 9.5, 3.4);
    let bulb = x.hypot(y - 24.0) - 6.0;
    let body = stem.min(bulb);
    // The bulb is always full: the level-0 waterline is the top of the bulb.
    c.fill(acc, body + c.w, 3.0 + c.w, 18.0 + c.w, true);
    let mut ol = body.max(-body - c.w);
    if ticks {
        for ty in [8.0, 13.0, 18.0] {
            ol = ol.min(rbox(x - 6.2, y - ty, 1.6, 0.6, 0.3));
        }
    }
    c.outline(acc, ol);
}

/// Distance to a polygon, negative inside (Inigo Quilez' formulation).
fn poly(p: (f32, f32), v: &[(f32, f32)]) -> f32 {
    let dot = |a: (f32, f32), b: (f32, f32)| a.0 * b.0 + a.1 * b.1;
    let sub = |a: (f32, f32), b: (f32, f32)| (a.0 - b.0, a.1 - b.1);
    let mut d = dot(sub(p, v[0]), sub(p, v[0]));
    let mut sign = 1.0;
    let mut j = v.len() - 1;
    for i in 0..v.len() {
        let e = sub(v[j], v[i]);
        let w = sub(p, v[i]);
        let t = (dot(w, e) / dot(e, e)).clamp(0.0, 1.0);
        let b = (w.0 - e.0 * t, w.1 - e.1 * t);
        d = d.min(dot(b, b));
        let c = [p.1 >= v[i].1, p.1 < v[j].1, e.0 * w.1 > e.1 * w.0];
        if c.iter().all(|&b| b) || c.iter().all(|&b| !b) {
            sign = -sign;
        }
        j = i;
    }
    sign * d.sqrt()
}

const BOLT: [(f32, f32); 6] = [
    (19.5, 8.0),
    (11.5, 18.5),
    (15.8, 18.5),
    (13.5, 25.5),
    (21.5, 14.0),
    (17.2, 14.0),
];

fn mouse(c: &Ctx, acc: &mut Acc) {
    let (x, y) = (c.x - 16.0, c.y - 16.5);
    let body = rbox(x, y, 8.0, 12.5, if y < 0.0 { 7.0 } else { 6.5 });
    let inset = c.w + 0.7;
    c.fill(acc, body + inset, 4.0 + inset, 29.0 - inset, false);
    let half = c.w * 0.5;
    // Button split: a line across and a divider above it; a wheel slot on larger sizes.
    let mut ol = body.max(-body - c.w);
    ol = ol.min(rbox(x, c.y - 11.0, 8.0, half, 0.0).max(body));
    ol = ol.min(rbox(x, c.y - 7.5, half, 3.5, 0.0).max(body));
    if c.size >= 28 {
        ol = ol.min(rbox(x, c.y - 7.5, 1.0, 2.2, 1.0));
    }
    c.outline(acc, ol);
    if c.style.charging {
        c.outline(acc, poly((c.x, c.y), &BOLT));
    }
}

/// Coverage of the sector that starts at `from` and runs `len` ≤ π radians clockwise.
fn sector(phi: f32, from: f32, len: f32, px_per_rad: f32) -> f32 {
    let tau = std::f32::consts::TAU;
    let mut r = phi - from;
    r -= tau * (r / tau).round();
    (0.5 + r * px_per_rad).clamp(0.0, 1.0) * (0.5 - (r - len) * px_per_rad).clamp(0.0, 1.0)
}

fn timer(c: &Ctx, acc: &mut Acc) {
    use std::f32::consts::{PI, TAU};
    let (x, y) = (c.x - 16.0, c.y - 16.0);
    let r = x.hypot(y);
    let ring = c.cov((r - 11.2).abs() - 1.8);
    acc.add(
        c.style.track,
        f32::from((c.style.track >> 24) as u8) / 255.0 * ring,
    );
    if c.level == 0 {
        return;
    }
    let end = f32::from(c.level.min(100)) / 100.0 * TAU;
    let phi = x.atan2(-y).rem_euclid(TAU);
    let pk = (r * c.k).max(1e-3);
    let arc = if c.level >= 100 {
        1.0
    } else if end <= PI {
        sector(phi, 0.0, end, pk)
    } else {
        1.0 - sector(phi, end, TAU - end, pk)
    };
    acc.add(c.style.fill, ring * arc);
    if c.size >= 32 && c.level < 100 {
        let d = (c.x - 16.0 - 11.2 * end.sin()).hypot(c.y - 16.0 + 11.2 * end.cos()) - 2.6;
        c.outline(acc, d);
    }
}

/// Pixels of `kind` drawn by code for exactly `size`×`size` (never scaled).
fn vector(kind: Kind, level: u8, size: u32, style: &Style) -> Vec<u32> {
    let k = size as f32 / UNITS;
    let w = (UNITS * OUTLINE_FRAC).max(1.0 / k);
    let mut c = Ctx {
        k,
        w,
        size,
        level,
        style,
        x: 0.0,
        y: 0.0,
    };
    let mut out = Vec::with_capacity((size * size) as usize);
    for py in 0..size {
        for px in 0..size {
            c.x = (px as f32 + 0.5) / k;
            c.y = (py as f32 + 0.5) / k;
            let mut acc = Acc(0);
            match kind {
                Kind::Cpu => cpu(&c, &mut acc),
                Kind::Ram => ram(&c, &mut acc),
                Kind::Gpu => gpu(&c, &mut acc),
                Kind::Mouse => mouse(&c, &mut acc),
                Kind::Timer => timer(&c, &mut acc),
            }
            out.push(acc.0);
        }
    }
    out
}

/// Pixels (ARGB, straight alpha, row-major `size`×`size`) of `kind` filled to `level` (0–100).
/// `None` below `MIN_SIZE`.
pub fn shape(kind: Kind, level: u8, size: u32, style: &Style) -> Option<Vec<u32>> {
    if size < MIN_SIZE {
        return None;
    }
    let level = level.min(100);
    if size < VECTOR_MIN_SIZE && kind != Kind::Timer {
        shape_picture(kind, level, size, style)
    } else {
        Some(vector(kind, level, size, style))
    }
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
        assert_eq!(list.len(), 8);
        for (k, size, a) in list {
            assert_eq!(a.rows.len(), size as usize, "{k:?} {size} height");
            for r in a.rows {
                assert_eq!(r.chars().count(), size as usize, "{k:?} {size} row {r}");
                assert!(r.chars().all(|c| "#oc.".contains(c)), "{k:?} {size} {r}");
            }
        }
    }

    #[test]
    fn fr_2_ac10_inner_rows_not_empty_and_base_fits() {
        for (k, size, a) in all_art() {
            assert!(inner_rows(a) > a.base, "{k:?} {size}");
            assert!(a.rows.iter().any(|r| r.contains('o')), "{k:?} {size}");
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
        // The ring is anti-aliased at every size, so it is not a picture.
        for k in KINDS.into_iter().filter(|&k| k != Kind::Timer) {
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
    fn fr_2_ac10_ring_is_smooth_at_picture_sizes() {
        for size in [16, 20] {
            let px = shape(Kind::Timer, 50, size, &STYLE).expect("ring");
            assert_eq!(px.len(), (size * size) as usize);
            assert_eq!(px[0], 0);
            assert!(
                px.iter().any(|&p| p >> 24 != 0 && p >> 24 != 0xFF),
                "{size}: no anti-aliased edge"
            );
        }
    }

    #[test]
    fn fr_2_ac10_charging_mouse_differs_at_picture_sizes() {
        let on = Style {
            charging: true,
            ..STYLE
        };
        for size in [16, 20] {
            let a = shape(Kind::Mouse, 100, size, &STYLE).expect("mouse");
            let b = shape(Kind::Mouse, 100, size, &on).expect("mouse");
            assert_ne!(a, b, "{size}");
            assert_eq!(
                shape(Kind::Cpu, 100, size, &STYLE),
                shape(Kind::Cpu, 100, size, &on)
            );
        }
    }

    #[test]
    fn fr_2_ac12_step_is_monotone_and_equal_steps_give_equal_pixels() {
        for size in [16, 19, 20, 23, 24, 32] {
            for k in KINDS {
                let mut prev: Option<(u8, Vec<u32>)> = None;
                for level in 0..=100u8 {
                    let (st, px) = (step(k, level, size), shape(k, level, size, &STYLE));
                    let px = px.expect("shape");
                    if let Some((ps, ppx)) = &prev {
                        assert!(st >= *ps, "{k:?} {size} {level}");
                        if st == *ps {
                            assert_eq!(&px, ppx, "{k:?} {size} {level}");
                        }
                    }
                    prev = Some((st, px));
                }
            }
        }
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

    const VECTOR_SIZES: [u32; 8] = [24, 28, 30, 32, 36, 40, 48, 64];

    #[test]
    fn fr_2_ac10_vector_buffer_size_corner_and_determinism() {
        for kind in KINDS {
            for size in VECTOR_SIZES {
                let a = shape(kind, 50, size, &STYLE).expect("vector");
                assert_eq!(a.len(), (size * size) as usize, "{kind:?} {size}");
                assert_eq!(a[0], 0, "{kind:?} {size} corner");
                assert_eq!(a, shape(kind, 50, size, &STYLE).expect("vector"));
            }
        }
    }

    #[test]
    fn fr_2_ac10_vector_level_changes_the_picture() {
        for kind in KINDS {
            for size in VECTOR_SIZES {
                let lo = shape(kind, 0, size, &STYLE).expect("vector");
                let hi = shape(kind, 100, size, &STYLE).expect("vector");
                assert_ne!(lo, hi, "{kind:?} {size}");
                let mid = shape(kind, 50, size, &STYLE).expect("vector");
                assert_ne!(lo, mid);
                assert_ne!(mid, hi);
            }
        }
    }

    #[test]
    fn fr_2_ac10_vector_fill_colour_appears_only_with_level() {
        let fill = STYLE.fill;
        let has_fill = |px: &[u32]| px.iter().any(|&p| p >> 24 == 0xFF && p & 0xFF_FFFF == fill);
        for kind in KINDS {
            // The thermometer bulb is full at level 0 by design.
            if kind != Kind::Gpu {
                assert!(
                    !has_fill(&shape(kind, 0, 32, &STYLE).expect("vector")),
                    "{kind:?}"
                );
            }
            assert!(
                has_fill(&shape(kind, 100, 32, &STYLE).expect("vector")),
                "{kind:?}"
            );
        }
    }

    #[test]
    fn fr_2_ac10_over_keeps_straight_alpha() {
        let mut a = Acc(0);
        a.add(0xFF_0000, 0.5);
        assert_eq!(a.0, 0x80FF_0000);
        a.add(0xFF_0000, 1.0);
        assert_eq!(a.0, 0xFFFF_0000);
    }

    #[test]
    fn fr_2_ac10_bolt_only_when_charging() {
        let on = Style {
            charging: true,
            ..STYLE
        };
        for size in VECTOR_SIZES {
            let a = shape(Kind::Mouse, 50, size, &STYLE).expect("vector");
            let b = shape(Kind::Mouse, 50, size, &on).expect("vector");
            assert_ne!(a, b, "{size}");
            let t1 = shape(Kind::Timer, 50, size, &STYLE).expect("vector");
            let t2 = shape(Kind::Timer, 50, size, &on).expect("vector");
            assert_eq!(t1, t2);
        }
    }

    #[test]
    fn fr_2_ac10_timer_arc_grows_with_the_level() {
        let fill = |px: &[u32]| {
            px.iter()
                .filter(|&&p| p >> 24 == 0xFF && p & 0xFF_FFFF == STYLE.fill)
                .count()
        };
        for size in VECTOR_SIZES {
            let mut prev = 0;
            for level in (0..=100).step_by(5) {
                let n = fill(&shape(Kind::Timer, level, size, &STYLE).expect("vector"));
                assert!(n >= prev, "{size} level {level}: {n} < {prev}");
                prev = n;
            }
            assert!(prev > 0);
        }
    }

    #[test]
    fn fr_2_ac10_thermometer_level_zero_keeps_the_bulb() {
        let px = shape(Kind::Gpu, 0, 48, &STYLE).expect("vector");
        // Bulb centre (16, 24) units = (24, 36) px at 48 px.
        assert_eq!(px[36 * 48 + 24], 0xFF00_0000 | STYLE.fill);
    }
}
