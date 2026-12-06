//! Logo art: fixed-colour pixel grids (`assets/brand/logo.txt`), parser and render. Pure, std only.
//!
//! Format: header lines `X = #RRGGBB` or `X = #RRGGBB/AA` (AA = alpha in hex) define the palette,
//! `.` is always transparent. Blocks `=== <name> <n>x<n>` hold `n` rows of `n` cells, `n` in
//! `grids::SIZES`; every mark has all four sizes.

use crate::error::Error;
use crate::grids::{self, SIZES};

/// The shipped art file.
pub const LOGO: &str = include_str!("../assets/brand/logo.txt");

/// One logo candidate: straight-alpha ARGB per size of `SIZES` (same order).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mark {
    pub name: String,
    pub grids: [Vec<u32>; 4],
}

/// Name, first line, grid per size.
type Entry = (String, usize, Slots);
type Slots = [Option<Vec<u32>>; 4];
/// Block being read: mark index, size index, header line, pixels, rows read.
type Open = (usize, usize, usize, Vec<u32>, usize);

fn err(line: usize, reason: &'static str) -> Error {
    Error::Grid { line, reason }
}

/// `#RRGGBB` or `#RRGGBB/AA` to ARGB.
fn color(s: &str) -> Option<u32> {
    let s = s.strip_prefix('#')?;
    let (rgb, a) = match s.split_once('/') {
        Some((rgb, a)) => (rgb, Some(a)),
        None => (s, None),
    };
    let hex = |t: &str, n: usize| {
        (t.len() == n && t.bytes().all(|b| b.is_ascii_hexdigit()))
            .then(|| u32::from_str_radix(t, 16).ok())
            .flatten()
    };
    let a = a.map_or(Some(0xFF), |a| hex(a, 2))?;
    Some(a << 24 | hex(rgb, 6)?)
}

fn palette_line(line: &str, no: usize, palette: &mut Vec<(char, u32)>) -> Result<(), Error> {
    let (key, value) = line.split_once('=').ok_or(err(no, "bad palette line"))?;
    let mut chars = key.trim().chars();
    let (Some(c), None) = (chars.next(), chars.next()) else {
        return Err(err(no, "bad palette line"));
    };
    if c == '.' {
        return Err(err(no, "palette character '.' is reserved"));
    }
    let argb = color(value.trim()).ok_or(err(no, "bad colour"))?;
    if palette.iter().any(|&(k, _)| k == c) {
        return Err(err(no, "palette character redefined"));
    }
    palette.push((c, argb));
    Ok(())
}

/// `=== name NxN` to the name and the index in `SIZES`.
fn block_header(line: &str, no: usize) -> Result<(String, usize), Error> {
    let tokens: Vec<&str> = line[4..].split_whitespace().collect();
    let (dims, name) = tokens
        .split_last()
        .ok_or(err(no, "malformed section header"))?;
    if name.is_empty() {
        return Err(err(no, "malformed section header"));
    }
    let size = match dims.split_once('x') {
        Some((w, h)) if w == h => w.parse::<u32>().map_err(|_| err(no, "bad size"))?,
        _ => return Err(err(no, "bad size")),
    };
    let at = SIZES
        .iter()
        .position(|&s| s == size)
        .ok_or(err(no, "unsupported size"))?;
    Ok((name.join(" "), at))
}

pub fn parse(text: &str) -> Result<Vec<Mark>, Error> {
    let mut palette: Vec<(char, u32)> = Vec::new();
    // name, first line, grid per size
    let mut marks: Vec<Entry> = Vec::new();
    // current block: (mark index, size index, header line, rows read)
    let mut cur: Option<Open> = None;

    fn close(cur: &mut Option<Open>, marks: &mut [Entry]) -> Result<(), Error> {
        if let Some((m, s, no, pixels, rows)) = cur.take() {
            if rows < SIZES[s] as usize {
                return Err(err(no, "too few rows"));
            }
            marks[m].2[s] = Some(pixels);
        }
        Ok(())
    }

    for (i, line) in text.lines().enumerate() {
        let no = i + 1;
        if line.starts_with("=== ") {
            close(&mut cur, &mut marks)?;
            let (name, s) = block_header(line, no)?;
            let m = match marks.iter().position(|m| m.0 == name) {
                Some(m) => m,
                None => {
                    marks.push((name, no, [None, None, None, None]));
                    marks.len() - 1
                }
            };
            if marks[m].2[s].is_some() {
                return Err(err(no, "duplicate section"));
            }
            cur = Some((m, s, no, Vec::new(), 0));
            continue;
        }
        let row = line.trim();
        if row.is_empty() {
            continue;
        }
        let Some((_, s, _, pixels, rows)) = cur.as_mut() else {
            palette_line(row, no, &mut palette)?;
            continue;
        };
        let n = SIZES[*s] as usize;
        if *rows >= n {
            return Err(err(no, "too many rows"));
        }
        if row.chars().count() != n {
            return Err(err(no, "row length differs from grid size"));
        }
        for c in row.chars() {
            pixels.push(if c == '.' {
                0
            } else {
                palette
                    .iter()
                    .find(|&&(k, _)| k == c)
                    .ok_or(err(no, "unknown symbol"))?
                    .1
            });
        }
        *rows += 1;
    }
    close(&mut cur, &mut marks)?;

    marks
        .into_iter()
        .map(|(name, no, [a, b, c, d])| match (a, b, c, d) {
            (Some(a), Some(b), Some(c), Some(d)) => Ok(Mark {
                name,
                grids: [a, b, c, d],
            }),
            _ => Err(err(no, "mark misses a size")),
        })
        .collect()
}

/// Pixels of `mark` on a `t*t` canvas via `grids::fit` / `grids::place`. `None` below 16.
pub fn render(mark: &Mark, t: u32) -> Option<Vec<u32>> {
    let fit = grids::fit(t)?;
    let at = SIZES.iter().position(|&s| s == fit.s)?;
    Some(grids::place(mark.grids.get(at)?, fit, t))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A grid text of `n` rows of `n` cells; row 0 is `first`, the rest `.`.
    fn block(name: &str, n: usize, first: &str) -> String {
        let mut s = format!(
            "=== {name} {n}x{n}\n{first}{}\n",
            ".".repeat(n - first.len())
        );
        s.push_str(&format!("{}\n", ".".repeat(n)).repeat(n - 1));
        s
    }

    fn mark_text(name: &str) -> String {
        SIZES
            .iter()
            .map(|&n| block(name, n as usize, "XY"))
            .collect()
    }

    const PALETTE: &str = "X = #102030\nY = #FF8000/80\n";

    fn line_of(text: &str) -> usize {
        match parse(text) {
            Err(Error::Grid { line, .. }) => line,
            other => panic!("expected Grid error, got {other:?}"),
        }
    }

    #[test]
    fn fr_12_ac1_parses_opaque_alpha_and_transparent() {
        let marks = parse(&format!(
            "{PALETTE}\r\n{}",
            mark_text("A").replace('\n', "\r\n")
        ))
        .expect("ok");
        assert_eq!(marks.len(), 1);
        assert_eq!(marks[0].name, "A");
        for (g, &n) in marks[0].grids.iter().zip(&SIZES) {
            assert_eq!(g.len(), (n * n) as usize);
            assert_eq!(g[..3], [0xFF10_2030, 0x80FF_8000, 0]);
        }
    }

    #[test]
    fn fr_12_ac1_two_marks_in_order() {
        let marks = parse(&format!("{PALETTE}{}{}", mark_text("A"), mark_text("B b"))).expect("ok");
        let names: Vec<_> = marks.iter().map(|m| m.name.as_str()).collect();
        assert_eq!(names, ["A", "B b"]);
    }

    #[test]
    fn fr_12_ac1_errors_carry_the_line() {
        assert_eq!(line_of("X : #000000\n"), 1); // no `=`
        assert_eq!(line_of("\nX = 000000\n"), 2); // no `#`
        assert_eq!(line_of("X = #00000G\n"), 1);
        assert_eq!(line_of("X = #000000/1\n"), 1);
        assert_eq!(line_of(". = #000000\n"), 1); // reserved
        assert_eq!(line_of("XY = #000000\n"), 1);
        assert_eq!(
            line_of(
                "X = #000000
X = #111111
"
            ),
            2
        ); // palette char redefined
        // unknown cell char Z on the first row (line 4: two palette lines plus the header)
        assert_eq!(line_of(&format!("{PALETTE}{}", block("A", 16, "XZ"))), 4);
        // row too long / too short
        assert_eq!(
            line_of(&format!("{PALETTE}=== A 16x16\n{}\n", ".".repeat(17))),
            4
        );
        assert_eq!(
            line_of(&format!("{PALETTE}=== A 16x16\n{}\n", ".".repeat(15))),
            4
        );
        // too few rows: error at the header
        assert_eq!(
            line_of(&format!("{PALETTE}=== A 16x16\n{}\n", ".".repeat(16))),
            3
        );
        // too many rows: at the 17th row
        let extra = format!("{}{}\n", block("A", 16, "X"), ".".repeat(16));
        assert_eq!(line_of(&format!("{PALETTE}{extra}")), 20); // header 3 + 17 rows - 1 + 1: the 17th row
        // size not in SIZES, non-square
        assert_eq!(line_of(&format!("{PALETTE}=== A 17x17\n")), 3);
        assert_eq!(line_of(&format!("{PALETTE}=== A 16x20\n")), 3);
        // duplicate name+size: second header
        let dup = format!("{}{}", block("A", 16, "X"), block("A", 16, "X"));
        assert_eq!(line_of(&format!("{PALETTE}{dup}")), 3 + 17);
        // missing size: at the mark's first header
        assert_eq!(line_of(&format!("{PALETTE}{}", block("A", 16, "X"))), 3);
    }

    #[test]
    fn fr_12_ac1_shipped_logo_parses() {
        let marks = parse(LOGO).expect("shipped logo parses");
        assert_eq!(marks.len(), 1);
        for m in &marks {
            for (g, &n) in m.grids.iter().zip(&SIZES) {
                assert_eq!(g.len(), (n * n) as usize);
            }
        }
    }

    #[test]
    fn fr_12_ac1_render_equals_fit_and_place() {
        let mark = &parse(&format!("{PALETTE}{}", mark_text("A"))).expect("ok")[0];
        for t in [16, 20, 24, 32, 48, 64, 256] {
            let fit = grids::fit(t).expect("ok");
            let at = SIZES.iter().position(|&s| s == fit.s).expect("ok");
            let got = render(mark, t).expect("ok");
            assert_eq!(got.len(), (t * t) as usize);
            assert_eq!(got, grids::place(&mark.grids[at], fit, t));
        }
        assert_eq!(render(mark, 15), None);
    }
}
