//! Pixel-grid art for the tray icons: parser for `assets/icons/TrayPulse grids PRO.txt`.
//! Pure, std only. Rendering comes in later S3D tasks.

use crate::error::Error;

/// The shipped art file, parsed once at start-up.
pub const PRO: &str = include_str!("../assets/icons/TrayPulse grids PRO.txt");
/// Grid sizes present in the art file.
pub const SIZES: [u32; 4] = [16, 20, 24, 32];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Cpu,
    Ram,
    Gpu,
    Mouse,
    MouseCharging,
    Timer,
}

/// Colours (0xRRGGBB) for one icon: outline digits 1..5, fill letters `n h d g` (`None` = no data,
/// empty silhouette) and the bolt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Paint {
    pub outline: [u32; 5],
    pub fill: Option<[u32; 4]>,
    pub bolt: u32,
}

const ICONS: [Icon; 6] = [
    Icon::Cpu,
    Icon::Ram,
    Icon::Gpu,
    Icon::Mouse,
    Icon::MouseCharging,
    Icon::Timer,
];

impl Icon {
    fn from_name(name: &str) -> Option<Icon> {
        Some(match name {
            "CPU" => Icon::Cpu,
            "RAM" => Icon::Ram,
            "GPU термометр" => Icon::Gpu,
            "Мышь обычная" => Icon::Mouse,
            "Мышь заряжается" => Icon::MouseCharging,
            "Таймер" => Icon::Timer,
            _ => return None,
        })
    }
}

/// One icon at one size: `a` is shape and alpha, `b` is shade; both row-major `size*size` bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Grid {
    pub size: u32,
    pub a: Vec<u8>,
    pub b: Option<Vec<u8>>,
}

/// All icons at all sizes.
#[derive(Debug, Clone)]
pub struct Grids {
    grids: Vec<Grid>, // index = icon * SIZES.len() + size index
}

fn slot(icon: Icon, size: u32) -> Option<usize> {
    let s = SIZES.iter().position(|&x| x == size)?;
    let i = ICONS.iter().position(|&x| x == icon)?;
    Some(i * SIZES.len() + s)
}

impl Grids {
    pub fn get(&self, icon: Icon, size: u32) -> Option<&Grid> {
        self.grids.get(slot(icon, size)?)
    }
}

/// Grid size `s`, integer scale `k` and the margin (left/top) on a `t`-pixel canvas.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fit {
    pub s: u32,
    pub k: u32,
    pub margin: u32,
}

/// Picks the grid size and scale maximising `s*k <= t`; ties go to the larger grid.
/// The odd extra pixel goes right/bottom. `None` below the smallest grid.
pub fn fit(t: u32) -> Option<Fit> {
    let mut best: Option<Fit> = None;
    for s in SIZES {
        let k = t / s;
        if k >= 1 && best.is_none_or(|b| s * k >= b.s * b.k) {
            best = Some(Fit {
                s,
                k,
                margin: (t - s * k) / 2,
            });
        }
    }
    best
}

/// Scales an `s*s` sprite by `k` (nearest neighbour) and centres it on a transparent `t*t` canvas.
pub fn place(sprite: &[u32], fit: Fit, t: u32) -> Vec<u32> {
    let (s, k, m, t) = (
        fit.s as usize,
        fit.k as usize,
        fit.margin as usize,
        t as usize,
    );
    let mut canvas = vec![0u32; t * t];
    for y in 0..s * k {
        for x in 0..s * k {
            if let (Some(&p), Some(c)) = (
                sprite.get((y / k) * s + x / k),
                canvas.get_mut((m + y) * t + m + x),
            ) {
                *c = p;
            }
        }
    }
    canvas
}

/// Rows of the grid that contain an `o` cell, top to bottom.
fn o_rows(grid: &Grid) -> Vec<usize> {
    let s = grid.size as usize;
    (0..s)
        .filter(|&y| grid.a.iter().skip(y * s).take(s).any(|&c| c == b'o'))
        .collect()
}

/// Row fill of `n` fill rows at `level` as whole rows and a fraction index (0 none, 1 = 1/3,
/// 2 = 2/3). Integer form of the script: `x = level * n / 100`, fraction `< 1/6` skip,
/// `< 1/2` 1/3, `< 5/6` 2/3, else one more full row.
fn row_fill(n: usize, level: u8) -> (usize, u8) {
    let v = usize::from(level.min(100)) * n;
    let (full, rem) = (v / 100, v % 100);
    match rem {
        r if r * 6 < 100 => (full, 0),
        r if r * 2 < 100 => (full, 1),
        r if r * 6 < 500 => (full, 2),
        _ => (full + 1, 0),
    }
}

/// Redraw key: equal keys give equal sprites. Rows icons: `full * 3 + fraction index` of the
/// row fill; ring: `level`.
#[cfg_attr(not(test), allow(dead_code))] // wired in S3D-T7
pub fn step(grid: &Grid, ring: bool, level: u8) -> u16 {
    if ring {
        return u16::from(level.min(100));
    }
    let (full, frac) = row_fill(o_rows(grid).len(), level);
    (full * 3 + usize::from(frac)) as u16
}

/// Number (0..=16) of the 4x4 sub-samples of cell `(x, y)` lying inside the clockwise-from-12
/// sector of `level` percent. The only float code of the renderer.
fn ring_cover(size: u32, x: u32, y: u32, level: u8) -> u8 {
    let c = f64::from(size) / 2.0;
    let level = f64::from(level.min(100)) / 100.0;
    let mut n = 0;
    for sy in 0..4 {
        for sx in 0..4 {
            let px = f64::from(x) + (f64::from(sx) + 0.5) / 4.0 - c;
            let py = f64::from(y) + (f64::from(sy) + 0.5) / 4.0 - c;
            let mut ang = px.atan2(-py); // clockwise from 12 o'clock
            if ang < 0.0 {
                ang += std::f64::consts::TAU;
            }
            if ang / std::f64::consts::TAU < level {
                n += 1;
            }
        }
    }
    n
}

/// Fill alpha of a ring cell from its coverage `c/16` (same quantisation as the row fill).
fn ring_alpha(c: u8) -> u8 {
    match c {
        c if c * 6 < 16 => 0,
        c if c * 2 < 16 => 85,
        c if c * 6 < 80 => 170,
        _ => 255,
    }
}

/// Straight-alpha ARGB sprite (`size*size`) of one grid. `level` 0..=100; `paint.fill` `None` is
/// the empty silhouette. `ring = true` fills `o` cells by angle (timer, no top-row highlight).
#[cfg_attr(not(test), allow(dead_code))] // wired in S3D-T7
pub fn sprite(grid: &Grid, ring: bool, level: u8, paint: &Paint) -> Vec<u32> {
    let s = grid.size as usize;
    let rows = o_rows(grid);
    // Fill alpha per row, bottom-up: full rows 255, then one partial row.
    let mut row_alpha = vec![0u8; s];
    let mut top = None;
    if !ring && paint.fill.is_some() {
        let (full, frac) = row_fill(rows.len(), level);
        for (i, &y) in rows.iter().rev().enumerate() {
            let a = match i {
                i if i < full => 255,
                i if i == full => [0, 85, 170][usize::from(frac)],
                _ => 0,
            };
            if a > 0 {
                row_alpha[y] = a;
                top = Some(y);
            }
        }
    }
    let argb = |a: u8, rgb: u32| u32::from(a) << 24 | rgb;
    let cell_alpha = |i: usize, y: usize| {
        if ring && paint.fill.is_some() {
            ring_alpha(ring_cover(grid.size, (i % s) as u32, y as u32, level))
        } else {
            row_alpha[y]
        }
    };
    grid.a
        .iter()
        .enumerate()
        .map(|(i, &c)| {
            let y = i / s;
            match c {
                b'#' | b'+' | b':' | b'=' | b'-' => {
                    let a = match c {
                        b'#' => 255,
                        b'+' => 168,
                        b':' => 84,
                        b'=' => 140,
                        _ => 128,
                    };
                    let d = grid.b.as_ref().and_then(|b| b.get(i)).copied();
                    let k = d
                        .filter(|d| (b'1'..=b'5').contains(d))
                        .map_or(2, |d| d - b'1');
                    argb(a, paint.outline[usize::from(k)])
                }
                b'o' => match paint.fill {
                    Some(fill) if cell_alpha(i, y) > 0 => {
                        let l = if Some(y) == top {
                            b'h'
                        } else {
                            grid.b
                                .as_ref()
                                .and_then(|b| b.get(i))
                                .copied()
                                .unwrap_or(b'n')
                        };
                        let k = match l {
                            b'h' => 1,
                            b'd' => 2,
                            b'g' => 3,
                            _ => 0,
                        };
                        argb(cell_alpha(i, y), fill[k])
                    }
                    _ => 0,
                },
                b'z' => argb(255, paint.bolt),
                _ => 0,
            }
        })
        .collect()
}

/// Pixels of `icon` on a `t*t` canvas: fit, sprite (ring for the timer), place. `None` below 16.
#[cfg_attr(not(test), allow(dead_code))] // wired in S3D-T7
pub fn render(grids: &Grids, icon: Icon, t: u32, level: u8, paint: &Paint) -> Option<Vec<u32>> {
    let fit = fit(t)?;
    let grid = grids.get(icon, fit.s)?;
    Some(place(
        &sprite(grid, icon == Icon::Timer, level, paint),
        fit,
        t,
    ))
}

fn err(line: usize, reason: &'static str) -> Error {
    Error::Grid { line, reason }
}

/// One `===` / `---` block of the file.
struct Block<'a> {
    is_b: bool,
    icon: Icon,
    size: u32,
    line: usize,
    rows: Vec<(usize, &'a str)>,
}

fn parse_header(line: &str, no: usize) -> Result<(Icon, u32), Error> {
    let tokens: Vec<&str> = line[4..].split_whitespace().collect();
    // name..., NxN, dash, "сетка", А/Б
    if tokens.len() < 5 {
        return Err(err(no, "malformed section header"));
    }
    let dims = tokens[tokens.len() - 4];
    let size = match dims.split_once('x') {
        Some((w, h)) if w == h => w.parse::<u32>().map_err(|_| err(no, "bad size"))?,
        _ => return Err(err(no, "bad size")),
    };
    if !SIZES.contains(&size) {
        return Err(err(no, "unsupported size"));
    }
    let name = tokens[..tokens.len() - 4].join(" ");
    let icon = Icon::from_name(&name).ok_or(err(no, "unknown icon name"))?;
    Ok((icon, size))
}

fn class_a(c: u8) -> Option<u8> {
    match c {
        b'#' | b'+' | b':' | b'=' | b'-' => Some(0),
        b'o' => Some(1),
        b'z' => Some(2),
        b'.' => Some(3),
        _ => None,
    }
}

fn class_b(c: u8) -> Option<u8> {
    match c {
        b'1'..=b'5' => Some(0),
        b'n' | b'h' | b'd' | b'g' => Some(1),
        b'z' => Some(2),
        b'.' => Some(3),
        _ => None,
    }
}

/// Reads the rows of one block into row-major bytes, checking size and symbols.
fn read_cells(block: &Block<'_>, classify: fn(u8) -> Option<u8>) -> Result<Vec<u8>, Error> {
    let n = block.size as usize;
    let mut cells = Vec::with_capacity(n * n);
    for &(no, row) in &block.rows {
        if row.len() != n {
            return Err(err(no, "row length differs from grid size"));
        }
        for &c in row.as_bytes() {
            if classify(c).is_none() {
                return Err(err(no, "unknown symbol"));
            }
            cells.push(c);
        }
    }
    if block.rows.len() > n {
        return Err(err(block.rows[n].0, "too many rows"));
    }
    if block.rows.len() < n {
        return Err(err(block.line, "too few rows"));
    }
    Ok(cells)
}

pub fn parse(text: &str) -> Result<Grids, Error> {
    // Split into blocks; everything before the first `=== ` is the header.
    let mut blocks: Vec<Block<'_>> = Vec::new();
    for (i, line) in text.lines().enumerate() {
        let no = i + 1;
        let is_a = line.starts_with("=== ");
        if is_a || line.starts_with("--- ") {
            let (icon, size) = parse_header(line, no)?;
            blocks.push(Block {
                is_b: !is_a,
                icon,
                size,
                line: no,
                rows: Vec::new(),
            });
        } else if let Some(block) = blocks.last_mut() {
            let row = line.trim();
            if !row.is_empty() {
                block.rows.push((no, row));
            }
        }
    }

    let mut grids: Vec<Option<Grid>> = vec![None; ICONS.len() * SIZES.len()];
    let mut a_line = vec![0usize; grids.len()];
    let mut last_a: Option<usize> = None;
    for block in &blocks {
        let at = slot(block.icon, block.size).ok_or(err(block.line, "unsupported size"))?;
        if !block.is_b {
            let a = read_cells(block, class_a)?;
            if grids[at].is_some() {
                return Err(err(block.line, "duplicate section"));
            }
            grids[at] = Some(Grid {
                size: block.size,
                a,
                b: None,
            });
            a_line[at] = block.line;
            last_a = Some(at);
        } else {
            // B must directly follow the A of the same icon and size.
            if last_a != Some(at) {
                return Err(err(
                    block.line,
                    "grid B does not follow grid A of the same size",
                ));
            }
            let b = read_cells(block, class_b)?;
            let grid = grids[at]
                .as_mut()
                .ok_or(err(block.line, "grid B without A"))?;
            if grid.b.is_some() {
                return Err(err(block.line, "duplicate section"));
            }
            for (k, (&ca, &cb)) in grid.a.iter().zip(&b).enumerate() {
                if class_a(ca) != class_b(cb) {
                    let row = block.rows[k / block.size as usize].0;
                    return Err(err(row, "grid B symbol does not fit grid A cell"));
                }
            }
            grid.b = Some(b);
        }
    }

    let mut out = Vec::with_capacity(grids.len());
    for (at, grid) in grids.into_iter().enumerate() {
        let grid = grid.ok_or(err(0, "missing grid A for an icon size"))?;
        if grid.b.is_none() && ICONS[at / SIZES.len()] != Icon::Timer {
            return Err(err(a_line[at], "missing grid B"));
        }
        out.push(grid);
    }
    Ok(Grids { grids: out })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `PRO` with the 1-based line `no` replaced by `f(line)`.
    fn edit(no: usize, f: impl Fn(&str) -> String) -> String {
        let mut lines: Vec<String> = PRO.lines().map(str::to_string).collect();
        lines[no - 1] = f(&lines[no - 1]);
        lines.join("\n")
    }

    /// `PRO` with the 1-based lines `from..=to` removed.
    fn cut(from: usize, to: usize) -> String {
        let lines: Vec<&str> = PRO
            .lines()
            .enumerate()
            .filter(|(i, _)| !(from..=to).contains(&(i + 1)))
            .map(|(_, l)| l)
            .collect();
        lines.join("\n")
    }

    fn put(c: char, at: usize) -> impl Fn(&str) -> String {
        move |l: &str| {
            let mut s: Vec<char> = l.chars().collect();
            s[at] = c;
            s.into_iter().collect()
        }
    }

    fn line_of(text: &str) -> usize {
        match parse(text) {
            Err(Error::Grid { line, .. }) => line,
            other => panic!("expected Error::Grid, got {other:?}"),
        }
    }

    #[test]
    fn fr_2_ac10_shipped_file_parses_completely() {
        let g = parse(PRO).expect("shipped art parses");
        for icon in ICONS {
            for size in SIZES {
                let grid = g.get(icon, size).expect("grid present");
                assert_eq!(grid.size, size);
                assert_eq!(grid.a.len(), (size * size) as usize);
                match grid.b {
                    Some(ref b) => assert_eq!(b.len(), (size * size) as usize),
                    None => assert_eq!(icon, Icon::Timer),
                }
                if icon != Icon::Timer {
                    assert!(grid.b.is_some());
                }
            }
        }
        assert!(g.get(Icon::Cpu, 17).is_none());
    }

    #[test]
    fn fr_2_ac10_short_row_is_rejected_at_its_line() {
        assert_eq!(line_of(&edit(38, |l| l[..15].to_string())), 38);
    }

    #[test]
    fn fr_2_ac10_extra_row_is_rejected_at_the_extra_line() {
        let mut lines: Vec<&str> = PRO.lines().collect();
        lines.insert(52, lines[51]); // after the last A row of CPU 16
        assert_eq!(line_of(&lines.join("\n")), 53);
    }

    #[test]
    fn fr_2_ac10_header_size_must_match_row_length() {
        let t = edit(71, |l| l.replace("20x20", "16x16"));
        assert_eq!(line_of(&t), 72);
    }

    #[test]
    fn fr_2_ac10_b_shorter_than_a_is_rejected_at_b_header() {
        assert_eq!(line_of(&cut(69, 69)), 53);
    }

    #[test]
    fn fr_2_ac10_b_with_other_size_than_a_is_rejected() {
        let t = edit(53, |l| l.replace("16x16", "20x20"));
        assert_eq!(line_of(&t), 53);
    }

    #[test]
    fn fr_2_ac10_unknown_symbol_in_a_and_in_b() {
        assert_eq!(line_of(&edit(40, put('x', 5))), 40);
        assert_eq!(line_of(&edit(57, put('q', 5))), 57);
    }

    #[test]
    fn fr_2_ac10_class_mismatch_per_cell() {
        // digit over an `o` cell (row 40 col 5 is `o`, B row 56 col 5 is `h`)
        assert_eq!(line_of(&edit(57, put('1', 5))), 57);
        // `n` over an outline cell (A row 39 col 4 is `#`)
        assert_eq!(line_of(&edit(56, put('n', 4))), 56);
        // `z` over an `o` cell
        assert_eq!(line_of(&edit(57, put('z', 5))), 57);
        // `.` over an outline cell
        assert_eq!(line_of(&edit(56, put('.', 4))), 56);
    }

    #[test]
    fn fr_2_ac10_missing_b_for_cpu_is_rejected() {
        assert_eq!(line_of(&cut(53, 70)), 36);
    }

    #[test]
    fn fr_2_ac10_unknown_name_size_and_duplicate() {
        assert_eq!(line_of(&edit(36, |l| l.replace("CPU", "CPX"))), 36);
        assert_eq!(line_of(&edit(36, |l| l.replace("16x16", "17x17"))), 36);
        let mut lines: Vec<&str> = PRO.lines().collect();
        let a_block: Vec<&str> = lines[35..52].to_vec(); // CPU 16 grid A
        lines.splice(52..52, a_block);
        assert_eq!(
            line_of(&lines.join(
                "
"
            )),
            53
        );
    }

    #[test]
    fn fr_2_ac10_missing_icon_size_is_rejected() {
        // drop all of CPU 20 (A and B)
        assert!(matches!(parse(&cut(71, 113)), Err(Error::Grid { .. })));
    }

    #[test]
    fn fr_2_ac10_fit_table() {
        let f = |s, k, margin| Some(Fit { s, k, margin });
        let table = [
            (16, f(16, 1, 0)),
            (17, f(16, 1, 0)),
            (18, f(16, 1, 1)),
            (19, f(16, 1, 1)),
            (20, f(20, 1, 0)),
            (21, f(20, 1, 0)),
            (22, f(20, 1, 1)),
            (23, f(20, 1, 1)),
            (24, f(24, 1, 0)),
            (25, f(24, 1, 0)),
            (26, f(24, 1, 1)),
            (27, f(24, 1, 1)),
            (28, f(24, 1, 2)),
            (29, f(24, 1, 2)),
            (30, f(24, 1, 3)),
            (31, f(24, 1, 3)),
            (32, f(32, 1, 0)),
            (33, f(32, 1, 0)),
            (34, f(32, 1, 1)),
            (35, f(32, 1, 1)),
            (36, f(32, 1, 2)),
            (37, f(32, 1, 2)),
            (38, f(32, 1, 3)),
            (39, f(32, 1, 3)),
            (40, f(20, 2, 0)),
            (41, f(20, 2, 0)),
            (42, f(20, 2, 1)),
            (43, f(20, 2, 1)),
            (44, f(20, 2, 2)),
            (45, f(20, 2, 2)),
            (46, f(20, 2, 3)),
            (47, f(20, 2, 3)),
            (48, f(24, 2, 0)),
            (49, f(24, 2, 0)),
            (50, f(24, 2, 1)),
            (51, f(24, 2, 1)),
            (52, f(24, 2, 2)),
            (53, f(24, 2, 2)),
            (54, f(24, 2, 3)),
            (55, f(24, 2, 3)),
            (56, f(24, 2, 4)),
            (57, f(24, 2, 4)),
            (58, f(24, 2, 5)),
            (59, f(24, 2, 5)),
            (60, f(20, 3, 0)),
            (61, f(20, 3, 0)),
            (62, f(20, 3, 1)),
            (63, f(20, 3, 1)),
            (64, f(32, 2, 0)),
        ];
        for (t, want) in table {
            assert_eq!(fit(t), want, "t = {t}");
        }
        // every size in 16..=64 fits inside the canvas with a symmetric margin
        for t in 16..=64 {
            let r = fit(t).expect("t >= 16");
            let used = r.s * r.k;
            assert!(used <= t && t - used - r.margin >= r.margin);
            assert!(t - used - 2 * r.margin <= 1);
        }
    }

    #[test]
    fn fr_2_ac10_fit_below_16_is_none() {
        assert_eq!(fit(15), None);
        assert_eq!(fit(0), None);
    }

    #[test]
    fn fr_2_ac10_place_scales_and_leaves_transparent_edge() {
        let fit = Fit {
            s: 2,
            k: 2,
            margin: 0,
        };
        let out = place(&[1, 2, 3, 4], fit, 5);
        #[rustfmt::skip]
        let want = [
            1, 1, 2, 2, 0,
            1, 1, 2, 2, 0,
            3, 3, 4, 4, 0,
            3, 3, 4, 4, 0,
            0, 0, 0, 0, 0,
        ];
        assert_eq!(out, want);
    }

    #[test]
    fn fr_2_ac10_place_centres_with_margin() {
        let fit = Fit {
            s: 2,
            k: 1,
            margin: 1,
        };
        let out = place(&[7, 8, 9, 10], fit, 5); // margin 1 left/top, 2 right/bottom
        #[rustfmt::skip]
        let want = [
            0, 0, 0, 0, 0,
            0, 7, 8, 0, 0,
            0, 9, 10, 0, 0,
            0, 0, 0, 0, 0,
            0, 0, 0, 0, 0,
        ];
        assert_eq!(out, want);
    }

    #[test]
    fn fr_2_ac10_crlf_text_parses() {
        assert!(parse(&PRO.replace('\n', "\r\n")).is_ok());
    }

    const PAINT: Paint = Paint {
        outline: [0x110000, 0x220000, 0x330000, 0x440000, 0x550000],
        fill: Some([0xAA0000, 0xBB0000, 0xCC0000, 0xDD0000]),
        bolt: 0xEE0000,
    };
    const NO_DATA: Paint = Paint {
        fill: None,
        ..PAINT
    };

    fn pro() -> Grids {
        parse(PRO).expect("shipped art parses")
    }

    fn cpu16(level: u8) -> Vec<u32> {
        let g = pro();
        sprite(g.get(Icon::Cpu, 16).expect("grid"), false, level, &PAINT)
    }

    /// Alpha of the `o` cell in column 5 of CPU 16 at `row` (rows 3..=12 are `o` rows).
    fn alpha_at(px: &[u32], x: usize, y: usize) -> u32 {
        px[y * 16 + x] >> 24
    }

    #[test]
    fn fr_2_ac10_row_fill_boundaries_cpu16() {
        // (level, alpha of row 10, the first row above the two full rows at level 25)
        for (level, a) in [(21, 0), (22, 85), (24, 85), (25, 170), (28, 170), (29, 255)] {
            // x = level * 10 / 100 = 2.1, 2.2, 2.4, 2.5, 2.8, 2.9
            let px = cpu16(level);
            assert_eq!(alpha_at(&px, 5, 10), a, "level {level}");
            assert_eq!(alpha_at(&px, 5, 12), 255);
            assert_eq!(alpha_at(&px, 5, 11), 255);
            assert_eq!(alpha_at(&px, 5, 9), 0);
        }
        let g = pro();
        let grid = g.get(Icon::Cpu, 16).expect("grid");
        assert_eq!(step(grid, false, 29), step(grid, false, 30));
        assert_ne!(step(grid, false, 28), step(grid, false, 29));
    }

    #[test]
    fn fr_2_ac10_level_25_top_row_is_h_and_partial() {
        let px = cpu16(25);
        // row 10 is the partial row (2/3 = 170) painted `h`; row 11 is by letter (`n`)
        assert_eq!(px[10 * 16 + 5], 0xAA_BB0000);
        assert_eq!(px[11 * 16 + 5], 0xFF_AA0000);
    }

    #[test]
    fn fr_2_ac10_cpu16_at_50_matches_hand_values() {
        let px = cpu16(50);
        // rows 8..=12 filled, row 8 is the top row (`h`), rows 3..=7 transparent
        assert_eq!(px[8 * 16 + 5], 0xFF_BB0000);
        assert_eq!(px[8 * 16 + 12], 0xFF_BB0000);
        assert_eq!(px[9 * 16 + 5], 0xFF_AA0000); // B `n`
        assert_eq!(px[9 * 16 + 3], 0xFF_BB0000); // B `h`
        assert_eq!(px[9 * 16 + 12], 0xFF_CC0000); // B `d`
        assert_eq!(px[12 * 16 + 5], 0xFF_CC0000); // B `d`
        for y in 3..8 {
            assert_eq!(px[y * 16 + 7], 0, "row {y}");
        }
        // outline: `#` (4,0), `:` (2,2), `=` (4,4), all digit 2, and `.` (0,0)
        assert_eq!(px[4], 0xFF_220000);
        assert_eq!(px[2 * 16 + 2], 0x54_220000);
        assert_eq!(px[4 * 16 + 4], 0x8C_220000);
        assert_eq!(px[0], 0);
    }

    #[test]
    fn fr_2_ac10_level_0_and_100_and_no_data() {
        let g = pro();
        for icon in [
            Icon::Cpu,
            Icon::Ram,
            Icon::Gpu,
            Icon::Mouse,
            Icon::MouseCharging,
        ] {
            for size in SIZES {
                let grid = g.get(icon, size).expect("grid");
                let o_cells = |px: &[u32]| {
                    grid.a
                        .iter()
                        .zip(px)
                        .filter(|&(&c, &p)| c == b'o' && p != 0)
                        .count()
                };
                let total = grid.a.iter().filter(|&&c| c == b'o').count();
                assert_eq!(o_cells(&sprite(grid, false, 0, &PAINT)), 0);
                assert_eq!(o_cells(&sprite(grid, false, 100, &PAINT)), total);
                for level in [0, 50, 100] {
                    assert_eq!(o_cells(&sprite(grid, false, level, &NO_DATA)), 0);
                }
            }
        }
        // top `o` row is `h` at 100: CPU 16 row 3
        assert_eq!(cpu16(100)[3 * 16 + 5], 0xFF_BB0000);
        // no data: outline is still drawn from the paint
        let grid = g.get(Icon::Cpu, 16).expect("grid");
        assert_eq!(sprite(grid, false, 50, &NO_DATA)[4], 0xFF_220000);
    }

    #[test]
    fn fr_2_ac10_outline_alpha_by_symbol() {
        let g = pro();
        let mut seen = std::collections::HashSet::new();
        for size in SIZES {
            for icon in [
                Icon::Cpu,
                Icon::Ram,
                Icon::Gpu,
                Icon::Mouse,
                Icon::MouseCharging,
            ] {
                let grid = g.get(icon, size).expect("grid");
                let px = sprite(grid, false, 50, &PAINT);
                for (&c, &p) in grid.a.iter().zip(&px) {
                    let want = match c {
                        b'#' => 255,
                        b'+' => 168,
                        b':' => 84,
                        b'=' => 140,
                        b'-' => 128,
                        _ => continue,
                    };
                    assert_eq!(p >> 24, want);
                    seen.insert(c);
                }
            }
        }
        assert_eq!(seen.len(), 5, "every outline symbol occurs in the art");
    }

    #[test]
    fn fr_2_ac10_bolt_is_always_painted() {
        let g = pro();
        for size in SIZES {
            let grid = g.get(Icon::MouseCharging, size).expect("grid");
            for (level, paint) in [(0, PAINT), (100, PAINT), (50, NO_DATA)] {
                let px = sprite(grid, false, level, &paint);
                let mut bolts = 0;
                for (&c, &p) in grid.a.iter().zip(&px) {
                    if c == b'z' {
                        assert_eq!(p, 0xFF_EE0000);
                        bolts += 1;
                    }
                }
                assert!(bolts > 0);
            }
        }
    }

    #[test]
    fn fr_2_ac10_step_monotone_and_equal_step_equal_sprite() {
        let g = pro();
        for icon in [
            Icon::Cpu,
            Icon::Ram,
            Icon::Gpu,
            Icon::Mouse,
            Icon::MouseCharging,
        ] {
            for size in SIZES {
                let grid = g.get(icon, size).expect("grid");
                let mut seen: Vec<(u16, Vec<u32>)> = Vec::new();
                let mut last = 0;
                for level in 0..=100 {
                    let k = step(grid, false, level);
                    assert!(k >= last);
                    last = k;
                    let px = sprite(grid, false, level, &PAINT);
                    match seen.iter().find(|(key, _)| *key == k) {
                        Some((_, old)) => assert_eq!(*old, px, "{icon:?} {size} level {level}"),
                        None => seen.push((k, px)),
                    }
                }
            }
        }
    }

    fn timer(size: u32, level: u8, paint: &Paint) -> Vec<u32> {
        let g = pro();
        sprite(g.get(Icon::Timer, size).expect("grid"), true, level, paint)
    }

    fn filled_o(size: u32, px: &[u32]) -> usize {
        let g = pro();
        let grid = g.get(Icon::Timer, size).expect("grid");
        grid.a
            .iter()
            .zip(px)
            .filter(|&(&c, &p)| c == b'o' && p != 0)
            .count()
    }

    #[test]
    fn fr_2_ac10_ring_cover_counts_and_quantised_steps() {
        // (x, y, level, count, alpha) on the 16 grid; counts computed with the script's timer_cov
        for (x, y, level, c, alpha) in [
            (8, 7, 4, 2, 0),
            (8, 7, 6, 3, 85),
            (6, 7, 80, 7, 85),
            (8, 0, 1, 8, 170),
            (8, 7, 19, 13, 170),
            (8, 7, 20, 14, 255),
        ] {
            assert_eq!(ring_cover(16, x, y, level), c, "({x},{y}) level {level}");
            assert_eq!(ring_alpha(c), alpha, "count {c}");
        }
        assert_eq!(ring_alpha(0), 0);
        assert_eq!(ring_alpha(16), 255);
        assert_eq!(ring_cover(32, 16, 15, 0), 0);
        assert_eq!(ring_cover(32, 16, 15, 100), 16);
    }

    #[test]
    fn fr_2_ac10_ring_runs_clockwise_from_12() {
        let g = pro();
        let grid = g.get(Icon::Timer, 16).expect("grid");
        let o = |x: usize, y: usize| grid.a[y * 16 + x] == b'o';
        assert!(o(10, 1) && o(5, 1));
        let t25 = timer(16, 25, &PAINT);
        assert_ne!(t25[16 + 10], 0, "top right quadrant filled");
        assert_eq!(t25[16 + 5], 0, "top left empty");
        assert_eq!(t25[16 + 10] >> 24, 255);
        // 50: right half yes, left half no; 75: top left still empty only above the 9 o'clock line
        let t50 = timer(16, 50, &PAINT);
        assert_ne!(filled_o(16, &t50), 0);
        for y in 0..16 {
            for x in 0..8 {
                assert!(grid.a[y * 16 + x] != b'o' || t50[y * 16 + x] == 0);
            }
        }
        assert_eq!(filled_o(16, &timer(16, 0, &PAINT)), 0);
        let total = grid.a.iter().filter(|&&c| c == b'o').count();
        assert_eq!(filled_o(16, &timer(16, 100, &PAINT)), total);
        assert_eq!(filled_o(16, &timer(16, 100, &NO_DATA)), 0);
    }

    #[test]
    fn fr_2_ac10_ring_filled_count_monotone() {
        for size in SIZES {
            let mut last = 0;
            for level in 0..=100 {
                let n = filled_o(size, &timer(size, level, &PAINT));
                assert!(n >= last, "size {size} level {level}");
                last = n;
            }
        }
    }

    #[test]
    fn fr_2_ac10_flat_has_one_outline_and_one_fill_colour() {
        let flat = Paint {
            outline: [0x808080; 5],
            fill: Some([0x3030FF; 4]),
            bolt: 0xEE0000,
        };
        let g = pro();
        // grid B (CPU has digits 1..5 and h/d/g letters) does not change the colour in Flat
        let grid = g.get(Icon::Cpu, 16).expect("grid");
        let px = sprite(grid, false, 100, &flat);
        let mut rgbs = std::collections::HashSet::new();
        for (&c, &p) in grid.a.iter().zip(&px) {
            if matches!(c, b'#' | b'+' | b':' | b'=' | b'-') {
                assert_eq!(p & 0xFFFFFF, 0x808080);
            }
            if c == b'o' {
                rgbs.insert(p & 0xFFFFFF);
            }
        }
        assert_eq!(rgbs, std::collections::HashSet::from([0x3030FF]));
        // the timer in Flat: every drawn pixel is the line or the fill colour
        let tg = g.get(Icon::Timer, 24).expect("grid");
        for (&c, &p) in tg.a.iter().zip(&timer(24, 60, &flat)) {
            match c {
                b'o' if p != 0 => assert_eq!(p & 0xFFFFFF, 0x3030FF),
                b'#' | b'+' | b':' | b'=' | b'-' => assert_eq!(p & 0xFFFFFF, 0x808080),
                _ => {}
            }
        }
    }

    #[test]
    fn fr_2_ac10_render_places_sprite_on_t_by_t_canvas() {
        let g = pro();
        for t in [16u32, 17, 28, 40, 64] {
            for icon in [Icon::Cpu, Icon::Timer] {
                let px = render(&g, icon, t, 50, &PAINT).expect("t >= 16");
                assert_eq!(px.len(), (t * t) as usize);
                let f = fit(t).expect("t >= 16");
                let want = place(
                    &sprite(
                        g.get(icon, f.s).expect("grid"),
                        icon == Icon::Timer,
                        50,
                        &PAINT,
                    ),
                    f,
                    t,
                );
                assert_eq!(px, want);
                assert_eq!(px, render(&g, icon, t, 50, &PAINT).expect("again"));
                let (t, m, used) = (t as usize, f.margin as usize, (f.s * f.k) as usize);
                for y in 0..t {
                    for x in 0..t {
                        if y < m || x < m || y >= m + used || x >= m + used {
                            assert_eq!(px[y * t + x], 0, "t {t} ({x},{y})");
                        }
                    }
                }
            }
        }
        // 28 px: 24 grid, margin 2, no scaling; 40 px: 20 grid scaled x2
        let px = render(&g, Icon::Cpu, 28, 0, &PAINT).expect("28");
        let s24 = sprite(g.get(Icon::Cpu, 24).expect("grid"), false, 0, &PAINT);
        assert_eq!(px[(2 + 5) * 28 + 2 + 7], s24[5 * 24 + 7]);
        let px = render(&g, Icon::Cpu, 40, 0, &PAINT).expect("40");
        let s20 = sprite(g.get(Icon::Cpu, 20).expect("grid"), false, 0, &PAINT);
        assert_eq!(px[11 * 40 + 9], s20[5 * 20 + 4]);
    }

    #[test]
    fn fr_2_ac10_render_below_16_is_none() {
        assert_eq!(render(&pro(), Icon::Cpu, 15, 50, &PAINT), None);
    }

    /// The script's float rule (`fill_map`) for rows icons; level is exact (0, .25, .5, .75, 1).
    fn script_alpha(n: usize, level: f64) -> Vec<u8> {
        let xv = level * n as f64;
        let mut full = xv.trunc() as usize;
        let f = xv - xv.trunc();
        let mut frac = if f < 1.0 / 6.0 {
            0.0
        } else if f < 0.5 {
            1.0 / 3.0
        } else if f < 5.0 / 6.0 {
            2.0 / 3.0
        } else {
            1.0
        };
        if frac == 1.0 {
            full += 1;
            frac = 0.0;
        }
        (0..n)
            .map(|i| {
                let q = if i < full {
                    1.0
                } else if i == full {
                    frac
                } else {
                    0.0
                };
                (q * 255.0_f64).round_ties_even() as u8
            })
            .collect()
    }

    #[test]
    fn fr_2_ac10_matches_the_script_at_sheet_levels() {
        let g = pro();
        for icon in [
            Icon::Cpu,
            Icon::Ram,
            Icon::Gpu,
            Icon::Mouse,
            Icon::MouseCharging,
        ] {
            for size in SIZES {
                let grid = g.get(icon, size).expect("grid");
                let rows = o_rows(grid);
                for level in [0u8, 25, 50, 75, 100] {
                    let want = script_alpha(rows.len(), f64::from(level) / 100.0);
                    let px = sprite(grid, false, level, &PAINT);
                    let s = size as usize;
                    for (i, &y) in rows.iter().rev().enumerate() {
                        for x in 0..s {
                            if grid.a[y * s + x] == b'o' {
                                assert_eq!(
                                    (px[y * s + x] >> 24) as u8,
                                    want[i],
                                    "{icon:?} {size} level {level} row {y}"
                                );
                            }
                        }
                    }
                }
            }
        }
    }
}
