//! Renders sample icons to `target/icons/` as PNG (dark and light background, plus x8 copies).

#[allow(dead_code)]
#[path = "../src/render.rs"]
mod render;

#[allow(dead_code)]
#[path = "../src/font.rs"]
mod font;

#[allow(dead_code)]
#[path = "../src/shapes.rs"]
mod shapes;

#[allow(dead_code)]
#[path = "../src/error.rs"]
mod error;

#[allow(dead_code)]
#[path = "../src/config.rs"]
mod config;

#[allow(dead_code)]
#[path = "../src/theme.rs"]
mod theme;

#[allow(dead_code)]
#[path = "../src/grids.rs"]
mod grids;

use std::fs::{self, File};
use std::io::BufWriter;
use std::path::Path;

const SIZES: [i32; 3] = [16, 24, 32];
const SCALE: usize = 8;
const WHITE: u32 = 0xFFFFFF;
const BLACK: u32 = 0x000000;

fn write_png(path: &Path, px: &[u32], size: usize) -> Result<(), Box<dyn std::error::Error>> {
    write_png_wh(path, px, size, size)
}

fn write_png_wh(
    path: &Path,
    px: &[u32],
    w: usize,
    h: usize,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut enc = png::Encoder::new(BufWriter::new(File::create(path)?), w as u32, h as u32);
    enc.set_color(png::ColorType::Rgb);
    enc.set_depth(png::BitDepth::Eight);
    let rgb: Vec<u8> = px
        .iter()
        .flat_map(|p| [(p >> 16) as u8, (p >> 8) as u8, *p as u8])
        .collect();
    enc.write_header()?.write_image_data(&rgb)?;
    Ok(())
}

/// Pixel-font sheet: one PNG per set and background (x8), a tile per symbol and sample string,
/// each tile is the icon canvas, tiles are split by a grey line.
fn font_sheets(dir: &Path) -> Result<(), Box<dyn std::error::Error>> {
    const TILES: [&str; 15] = [
        "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "–", "42", "88", "100", "199",
    ];
    const GREY: u32 = 0x808080;
    for (si, set) in font::SETS.iter().enumerate() {
        let size = set.size as usize;
        let k = font::pick(set.size).map_or(1, |p| p.1);
        let name = set.size.to_string();
        let tile = size + 1;
        let (w, h) = (tile * TILES.len() + 1, tile + 1);
        for (theme, fg, bg) in [("dark", WHITE, BLACK), ("light", BLACK, WHITE)] {
            let mut img = vec![GREY; w * h];
            for (t, text) in TILES.iter().enumerate() {
                let g = font::layout_in(si, k, text, set.size).ok_or("does not fit")?;
                for y in 0..size {
                    for x in 0..size {
                        img[(y + 1) * w + 1 + t * tile + x] = bg;
                    }
                }
                for (x, y) in g.pixels {
                    img[(y as usize + 1) * w + 1 + t * tile + x as usize] = fg;
                }
            }
            let big: Vec<u32> = (0..w * SCALE * h * SCALE)
                .map(|i| img[(i / (w * SCALE) / SCALE) * w + (i % (w * SCALE)) / SCALE])
                .collect();
            let path = dir.join(format!("font-sheet-{name}-{theme}.png"));
            write_png_wh(&path, &big, w * SCALE, h * SCALE)?;
        }
    }
    Ok(())
}

/// Prints the «199» layout table and writes `font-compare-{dark,light}.png`: 16 px 1 px stroke, 16 px
/// 2 px stroke and 32 px stacked on black, x8.
fn font_compare(dir: &Path) -> Result<(), Box<dyn std::error::Error>> {
    const TILES: [&str; 14] = [
        "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "–", "42", "100", "199",
    ];
    println!("size  stroke  digit h  stroke/h  \"199\" width  left  right");
    let rows: Vec<usize> = (0..font::SETS.len()).collect();
    for &si in &rows {
        let set = font::SETS[si];
        let g = font::layout_in(si, 1, "199", set.size).ok_or("199 does not fit")?;
        let (x0, x1) = g
            .pixels
            .iter()
            .fold((u32::MAX, 0), |(a, b), p| (a.min(p.0), b.max(p.0)));
        let dash = font::layout_in(si, 1, "–", set.size).ok_or("dash does not fit")?;
        let rows = |g: &font::Glyphs| {
            let ys = g.pixels.iter().map(|p| p.1);
            ys.clone().max().unwrap_or(0) - ys.min().unwrap_or(0) + 1
        };
        let stroke = rows(&dash);
        let h = g.pixels.iter().map(|p| p.1).max().unwrap_or(0)
            - g.pixels.iter().map(|p| p.1).min().unwrap_or(0)
            + 1;
        println!(
            "{:>4}{:>8}{:>9}{:>9.0}%{:>12}{:>6}{:>7}",
            set.size,
            stroke,
            h,
            100.0 * stroke as f64 / h as f64,
            x1 - x0 + 1,
            x0,
            set.size - 1 - x1
        );
    }
    let pick: Vec<usize> = (0..font::SETS.len()).collect();
    let size_max = 32usize;
    let w = (size_max + 1) * TILES.len() + 1;
    let rows_h: Vec<usize> = pick
        .iter()
        .map(|&si| font::SETS[si].size as usize + 1)
        .collect();
    let h = rows_h.iter().sum::<usize>() + 1;
    for (theme, fg, bg) in [("dark", WHITE, BLACK), ("light", BLACK, WHITE)] {
        let mut img = vec![0x808080; w * h];
        let mut top = 1;
        for (&si, rh) in pick.iter().zip(&rows_h) {
            let size = font::SETS[si].size as usize;
            for (t, text) in TILES.iter().enumerate() {
                let g = font::layout_in(si, 1, text, size as u32).ok_or("does not fit")?;
                for y in 0..size {
                    for x in 0..size {
                        img[(top + y) * w + 1 + t * (size_max + 1) + x] = bg;
                    }
                }
                for (x, y) in g.pixels {
                    img[(top + y as usize) * w + 1 + t * (size_max + 1) + x as usize] = fg;
                }
            }
            top += rh;
        }
        let big: Vec<u32> = (0..w * SCALE * h * SCALE)
            .map(|i| img[(i / (w * SCALE) / SCALE) * w + (i % (w * SCALE)) / SCALE])
            .collect();
        let path = dir.join(format!("font-compare-{theme}.png"));
        write_png_wh(&path, &big, w * SCALE, h * SCALE)?;
    }
    Ok(())
}

/// Preview colours per theme: (green, yellow, red, blue, outline, track, gold).
struct Palette {
    green: u32,
    yellow: u32,
    red: u32,
    blue: u32,
    outline: u32,
    track: u32,
    gold: u32,
}

const DARK: Palette = Palette {
    green: 0x6CCB5F,
    yellow: 0xF2C94C,
    red: 0xFF6B6B,
    blue: 0x60A5FA,
    outline: 0xA6_A6A6,
    track: 0x40FF_FFFF,
    gold: 0xD4A82F,
};
const LIGHT: Palette = Palette {
    green: 0x0F7B0F,
    yellow: 0xA06A00,
    red: 0xC42B1C,
    blue: 0x0F5FB8,
    outline: 0x59_5959,
    track: 0x4000_0000,
    gold: 0xA67C00,
};

const LEVELS: [u8; 5] = [0, 25, 50, 75, 100];
const COLUMNS: [(shapes::Kind, bool); 6] = [
    (shapes::Kind::Cpu, false),
    (shapes::Kind::Ram, false),
    (shapes::Kind::Gpu, false),
    (shapes::Kind::Mouse, false),
    (shapes::Kind::Mouse, true),
    (shapes::Kind::Timer, false),
];

/// Preview thresholds (not the app's): load above 60 yellow, above 85 red; mouse at or below 40
/// yellow, at or below 20 red; charging and the timer have their own colour.
fn tone(p: &Palette, kind: shapes::Kind, charging: bool, level: u8) -> u32 {
    use shapes::Kind::*;
    match kind {
        Timer => p.blue,
        Mouse if charging => p.green,
        Mouse if level <= 20 => p.red,
        Mouse if level <= 40 => p.yellow,
        Mouse => p.green,
        _ if level > 85 => p.red,
        _ if level > 60 => p.yellow,
        _ => p.green,
    }
}

/// 3x5 letters for the sheet labels.
fn label_glyph(c: char) -> [&'static str; 5] {
    match c {
        'V' => ["#.#", "#.#", "#.#", "#.#", ".#."],
        'E' => ["###", "#..", "##.", "#..", "###"],
        'C' => [".##", "#..", "#..", "#..", ".##"],
        'P' => ["##.", "#.#", "##.", "#..", "#.."],
        'U' => ["#.#", "#.#", "#.#", "#.#", "###"],
        'R' => ["##.", "#.#", "##.", "#.#", "#.#"],
        'A' => [".#.", "#.#", "###", "#.#", "#.#"],
        'M' => ["#.#", "###", "###", "#.#", "#.#"],
        'G' => [".##", "#..", "#.#", "#.#", ".##"],
        'S' => [".##", "#..", ".#.", "..#", "##."],
        'H' => ["#.#", "#.#", "###", "#.#", "#.#"],
        'F' => ["###", "#..", "##.", "#..", "#.."],
        'L' => ["#..", "#..", "#..", "#..", "###"],
        'T' => ["###", ".#.", ".#.", ".#.", ".#."],
        'O' => ["###", "#.#", "#.#", "#.#", "###"],
        _ => ["###", ".#.", ".#.", ".#.", "###"],
    }
}

/// Nearest-neighbour upscale of a `w`x`h` image.
fn scale_wh(px: &[u32], w: usize, h: usize, f: usize) -> Vec<u32> {
    (0..w * f * h * f)
        .map(|i| px[(i / (w * f) / f) * w + (i % (w * f)) / f])
        .collect()
}

/// One sheet: rows are levels 0, 25, 50, 75, 100, columns CPU, RAM, GPU, mouse, mouse on the dock,
/// timer. `picture` forces the picture drawing (at 24 px the 20 px picture centred).
fn shapes_sheet(
    size: u32,
    p: &Palette,
    bg: u32,
    picture: bool,
    label: &str,
) -> Result<(Vec<u32>, usize, usize), Box<dyn std::error::Error>> {
    const PAD: usize = 4;
    const LABEL_H: usize = 8;
    let s = size as usize;
    let top = if label.is_empty() { 0 } else { LABEL_H };
    let w = COLUMNS.len() * (s + PAD) + PAD;
    let h = top + LEVELS.len() * (s + PAD) + PAD;
    let mut img = vec![bg; w * h];
    for (i, ch) in label.chars().enumerate() {
        for (y, row) in label_glyph(ch).iter().enumerate() {
            for (x, c) in row.bytes().enumerate() {
                if c == b'#' {
                    img[(1 + y) * w + PAD + i * 4 + x] = p.outline;
                }
            }
        }
    }
    for (ci, &(kind, charging)) in COLUMNS.iter().enumerate() {
        for (ri, &level) in LEVELS.iter().enumerate() {
            let style = shapes::Style {
                fill: tone(p, kind, charging, level),
                outline: p.outline,
                track: p.track,
                accent: p.gold,
                charging,
            };
            let px = if picture {
                shapes::shape_picture(kind, level, size, &style)
            } else {
                shapes::shape(kind, level, size, &style)
            }
            .ok_or("no shape for this size")?;
            let tile = render::on_background(&px, bg);
            for y in 0..s {
                let at = (top + PAD + ri * (s + PAD) + y) * w + PAD + ci * (s + PAD);
                img[at..at + s].copy_from_slice(&tile[y * s..(y + 1) * s]);
            }
        }
    }
    Ok((img, w, h))
}

fn shapes_sheets(dir: &Path) -> Result<(), Box<dyn std::error::Error>> {
    for size in [16u32, 20, 24, 28, 32, 40, 48, 64] {
        // At 24 px both drawings are shown and labelled (VEC / PIC); the app draws one of them.
        let variants: &[(&str, bool, &str)] = if size == 24 {
            &[("", false, "VEC"), ("-picture", true, "PIC")]
        } else {
            &[("", false, "")]
        };
        for &(suffix, picture, label) in variants {
            for (theme, pal, bg) in [("dark", &DARK, BLACK), ("light", &LIGHT, WHITE)] {
                let (img, w, h) = shapes_sheet(size, pal, bg, picture, label)?;
                let name = format!("shapes-sheet-{size}{suffix}-{theme}");
                write_png_wh(&dir.join(format!("{name}.png")), &img, w, h)?;
                let big = scale_wh(&img, w, h, SCALE);
                write_png_wh(
                    &dir.join(format!("{name}-x{SCALE}.png")),
                    &big,
                    w * SCALE,
                    h * SCALE,
                )?;
            }
        }
    }
    Ok(())
}

/// Preview-only status rule of the PRO header (the app uses config thresholds): loads 25/50 green,
/// 75 yellow, 100 red; mouse 25 red, 50 yellow, 75/100 green; no data (`None`) grey.
fn preview_tone(icon: grids::Icon, level: Option<u8>) -> theme::Tone {
    use grids::Icon::*;
    use theme::Tone;
    let Some(l) = level else {
        return Tone::None;
    };
    match icon {
        Timer => Tone::Timer,
        Mouse | MouseCharging => match l {
            ..=25 => Tone::Crit,
            26..=50 => Tone::Warn,
            _ => Tone::Ok,
        },
        _ => match l {
            ..=50 => Tone::Ok,
            51..=75 => Tone::Warn,
            _ => Tone::Crit,
        },
    }
}

/// Writes `<name>.png` and `<name>-x8.png`, returns the two file names.
fn write_with_x8(
    dir: &Path,
    name: &str,
    (img, w, h): (Vec<u32>, usize, usize),
) -> Result<[String; 2], Box<dyn std::error::Error>> {
    let big_name = format!("{name}-x{SCALE}.png");
    write_png_wh(&dir.join(format!("{name}.png")), &img, w, h)?;
    let big = scale_wh(&img, w, h, SCALE);
    write_png_wh(&dir.join(&big_name), &big, w * SCALE, h * SCALE)?;
    Ok([format!("{name}.png"), big_name])
}

fn draw_label(img: &mut [u32], w: usize, x: usize, y: usize, text: &str, c: u32) {
    for (i, ch) in text.chars().enumerate() {
        for (gy, row) in label_glyph(ch).iter().enumerate() {
            for (gx, b) in row.bytes().enumerate() {
                if b == b'#' {
                    img[(y + gy) * w + x + i * 4 + gx] = c;
                }
            }
        }
    }
}

/// Grid sheet for grid size `s`: rows are the five Shaded shapes, the Shaded and the Flat timer;
/// columns are no data, 25, 50, 75, 100.
fn grids_sheet(
    g: &grids::Grids,
    s: u32,
    colors: &theme::GridColors,
    bg: u32,
) -> Result<(Vec<u32>, usize, usize), Box<dyn std::error::Error>> {
    use grids::Icon::*;
    const PAD: usize = 4;
    const LABEL_W: usize = 14;
    const ROWS: [(&str, grids::Icon, bool); 7] = [
        ("CPU", Cpu, false),
        ("RAM", Ram, false),
        ("GPU", Gpu, false),
        ("MSE", Mouse, false),
        ("CHG", MouseCharging, false),
        ("TMR", Timer, false),
        ("FLT", Timer, true),
    ];
    const COLS: [Option<u8>; 5] = [None, Some(25), Some(50), Some(75), Some(100)];
    let n = s as usize;
    let w = LABEL_W + COLS.len() * (n + PAD) + PAD;
    let h = ROWS.len() * (n + PAD) + PAD;
    let mut img = vec![bg; w * h];
    for (ri, &(label, icon, flat)) in ROWS.iter().enumerate() {
        let top = PAD + ri * (n + PAD);
        draw_label(
            &mut img,
            w,
            1,
            top + n.saturating_sub(5) / 2,
            label,
            colors.grey,
        );
        for (ci, &level) in COLS.iter().enumerate() {
            let paint = colors.paint(preview_tone(icon, level), flat);
            let px = grids::render(g, icon, s, level.unwrap_or(0), &paint)
                .ok_or("no grid for this size")?;
            let tile = render::on_background(&px, bg);
            for y in 0..n {
                let at = (top + y) * w + LABEL_W + PAD + ci * (n + PAD);
                img[at..at + n].copy_from_slice(&tile[y * n..(y + 1) * n]);
            }
        }
    }
    Ok((img, w, h))
}

/// Placed sizes: T 28, 40, 48 (24 + margin 2, 20 x2, 24 x2) for the CPU and the Flat timer at 50 %;
/// each tile is drawn on a slightly different square so the margin is visible.
fn placed_sheet(
    g: &grids::Grids,
    colors: &theme::GridColors,
    bg: u32,
    tile_bg: u32,
) -> Result<(Vec<u32>, usize, usize), Box<dyn std::error::Error>> {
    const PAD: usize = 4;
    const LABEL_W: usize = 14;
    const TS: [u32; 3] = [28, 40, 48];
    let w = LABEL_W + TS.iter().map(|&t| t as usize + PAD).sum::<usize>() + PAD;
    let h = 2 * (48 + PAD) + PAD;
    let mut img = vec![bg; w * h];
    for (ri, (label, icon, flat, tone)) in [
        ("CPU", grids::Icon::Cpu, false, theme::Tone::Ok),
        ("FLT", grids::Icon::Timer, true, theme::Tone::Timer),
    ]
    .into_iter()
    .enumerate()
    {
        let top = PAD + ri * (48 + PAD);
        draw_label(&mut img, w, 1, top + 21, label, colors.grey);
        let mut left = LABEL_W + PAD;
        for t in TS {
            let n = t as usize;
            let px = grids::render(g, icon, t, 50, &colors.paint(tone, flat))
                .ok_or("no grid for this size")?;
            let tile = render::on_background(&px, tile_bg);
            for y in 0..n {
                let at = (top + y) * w + left;
                img[at..at + n].copy_from_slice(&tile[y * n..(y + 1) * n]);
            }
            left += n + PAD;
        }
    }
    Ok((img, w, h))
}

/// Writes all grid sheets and checks that every file exists and is not empty.
fn grids_sheets(dir: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let g = grids::parse(grids::PRO)?;
    let none = config::Palette::default();
    let mut files = Vec::new();
    for (theme, light, bg, tile_bg) in [
        ("dark", false, 0x202020, 0x2C2C2C),
        ("light", true, 0xF0F0F0, 0xE2E2E2),
    ] {
        let colors = theme::grid_colors(Some(light as u32), &none, &none);
        for s in grids::SIZES {
            let name = format!("grids-{s}-{theme}");
            files.extend(write_with_x8(dir, &name, grids_sheet(&g, s, &colors, bg)?)?);
        }
        let name = format!("grids-placed-{theme}");
        files.extend(write_with_x8(
            dir,
            &name,
            placed_sheet(&g, &colors, bg, tile_bg)?,
        )?);
    }
    for f in files {
        if fs::metadata(dir.join(&f))?.len() == 0 {
            return Err(format!("{f} is empty").into());
        }
    }
    Ok(())
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let dir = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/target/icons"));
    fs::create_dir_all(dir)?;
    grids_sheets(dir)?;
    font_compare(dir)?;
    font_sheets(dir)?;
    shapes_sheets(dir)?;
    for (text, name) in [
        ("7", "7"),
        ("42", "42"),
        ("100", "100"),
        (render::NO_VALUE, "none"),
    ] {
        for size in SIZES {
            // Dark theme: white text on black; light theme: black text on white.
            for (theme, fg, bg) in [("dark", WHITE, BLACK), ("light", BLACK, WHITE)] {
                let img = render::on_background(
                    &render::pixels(text, size, fg).map_err(|e| e.to_string())?,
                    bg,
                );
                let s = size as usize;
                write_png(&dir.join(format!("{name}-{size}-{theme}.png")), &img, s)?;
                let big = render::scale_nearest(&img, s, SCALE);
                write_png(
                    &dir.join(format!("{name}-{size}-{theme}-x{SCALE}.png")),
                    &big,
                    s * SCALE,
                )?;
            }
        }
    }
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("dump_icons: {e}");
        std::process::exit(1);
    }
}
