//! Renders sample icons to `target/icons/` as PNG (dark and light background, plus x8 copies).

#[allow(dead_code)]
#[path = "../src/render.rs"]
mod render;

#[allow(dead_code)]
#[path = "../src/font.rs"]
mod font;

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
        let name = match (set.alt, set.size) {
            (true, _) => "16b".to_string(),
            (false, 16) => "16a".to_string(),
            (false, n) => n.to_string(),
        };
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

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let dir = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/target/icons"));
    fs::create_dir_all(dir)?;
    font_sheets(dir)?;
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
