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
    fn fr_2_ac10_crlf_text_parses() {
        assert!(parse(&PRO.replace('\n', "\r\n")).is_ok());
    }
}
