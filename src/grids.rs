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
}
