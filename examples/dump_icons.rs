//! Renders sample icons to `target/icons/` as PNG (dark and light background, plus x8 copies).

#[allow(dead_code)]
#[path = "../src/render.rs"]
mod render;

use std::fs::{self, File};
use std::io::BufWriter;
use std::path::Path;

const SIZES: [i32; 3] = [16, 24, 32];
const SCALE: usize = 8;
const WHITE: u32 = 0xFFFFFF;
const BLACK: u32 = 0x000000;

fn write_png(path: &Path, px: &[u32], size: usize) -> Result<(), Box<dyn std::error::Error>> {
    let mut enc = png::Encoder::new(
        BufWriter::new(File::create(path)?),
        size as u32,
        size as u32,
    );
    enc.set_color(png::ColorType::Rgb);
    enc.set_depth(png::BitDepth::Eight);
    let rgb: Vec<u8> = px
        .iter()
        .flat_map(|p| [(p >> 16) as u8, (p >> 8) as u8, *p as u8])
        .collect();
    enc.write_header()?.write_image_data(&rgb)?;
    Ok(())
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let dir = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/target/icons"));
    fs::create_dir_all(dir)?;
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
