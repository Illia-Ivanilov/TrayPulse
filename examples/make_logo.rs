//! Writes the logo files from `assets/brand/logo.txt`: `assets/app.ico`, the README logo, the
//! social preview and the installer wizard images in `assets/brand/`. Run by hand
//! (`cargo run --example make_logo`), never by the build; the output is deterministic.

// the example includes the whole module but uses only part of it
#[allow(dead_code)]
#[path = "../src/error.rs"]
mod error;

// the example includes the whole module but uses only part of it
#[allow(dead_code)]
#[path = "../src/grids.rs"]
mod grids;

// the example includes the whole module but uses only part of it
#[allow(dead_code)]
#[path = "../src/logo.rs"]
mod logo;

use std::fs;
use std::path::Path;

type Res<T> = Result<T, Box<dyn std::error::Error>>;

/// ICO sizes: 16..64 as 32-bit DIB, 256 as PNG.
const ICO_SIZES: [u32; 7] = [16, 20, 24, 32, 48, 64, 256];

/// PNG (RGBA 8 bit) of straight-alpha ARGB pixels.
fn png_rgba(px: &[u32], w: u32, h: u32) -> Res<Vec<u8>> {
    let mut out = Vec::new();
    let mut enc = png::Encoder::new(&mut out, w, h);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    let rgba: Vec<u8> = px
        .iter()
        .flat_map(|p| [(p >> 16) as u8, (p >> 8) as u8, *p as u8, (p >> 24) as u8])
        .collect();
    enc.write_header()?.write_image_data(&rgba)?;
    Ok(out)
}

/// Social preview: the 32 px grid x12 centred on the dark panel, opaque RGB (GitHub crops
/// transparency badly), no text.
fn social_preview(mark: &logo::Mark) -> Res<Vec<u8>> {
    const W: u32 = 1280;
    const H: u32 = 640;
    const K: u32 = 12;
    const BG: u32 = 0x20_20_20;
    let grid = mark
        .grids
        .get(
            grids::SIZES
                .iter()
                .position(|&s| s == 32)
                .ok_or("no 32 in SIZES")?,
        )
        .ok_or("no 32 px grid")?;
    let (x0, y0) = ((W - 32 * K) / 2, (H - 32 * K) / 2);
    let mut rgb = Vec::with_capacity((W * H * 3) as usize);
    for y in 0..H {
        for x in 0..W {
            let (gx, gy) = (x.wrapping_sub(x0) / K, y.wrapping_sub(y0) / K);
            let p = if gx < 32 && gy < 32 {
                grid.get((gy * 32 + gx) as usize).copied().unwrap_or(0)
            } else {
                0
            };
            let a = p >> 24;
            for shift in [16, 8, 0] {
                let (s, d) = ((p >> shift) & 0xFF, (BG >> shift) & 0xFF);
                rgb.push(((s * a + d * (255 - a) + 127) / 255) as u8);
            }
        }
    }
    let mut out = Vec::new();
    let mut enc = png::Encoder::new(&mut out, W, H);
    enc.set_color(png::ColorType::Rgb);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header()?.write_image_data(&rgb)?;
    Ok(out)
}

/// Installer side image: the logo, 3/4 of the width, centred on the dark panel, opaque RGB.
fn wizard_large(mark: &logo::Mark, w: u32, h: u32) -> Res<Vec<u8>> {
    const BG: u32 = 0x20_20_20;
    let t = w * 3 / 4;
    let px = logo::render(mark, t).ok_or("no logo grid for this size")?;
    let (x0, y0) = ((w - t) / 2, (h - t) / 2);
    let mut rgb = Vec::with_capacity((w * h * 3) as usize);
    for y in 0..h {
        for x in 0..w {
            let (lx, ly) = (x.wrapping_sub(x0), y.wrapping_sub(y0));
            let p = if lx < t && ly < t {
                px.get((ly * t + lx) as usize).copied().unwrap_or(0)
            } else {
                0
            };
            let a = p >> 24;
            for shift in [16, 8, 0] {
                let (s, d) = ((p >> shift) & 0xFF, (BG >> shift) & 0xFF);
                rgb.push(((s * a + d * (255 - a) + 127) / 255) as u8);
            }
        }
    }
    let mut out = Vec::new();
    let mut enc = png::Encoder::new(&mut out, w, h);
    enc.set_color(png::ColorType::Rgb);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header()?.write_image_data(&rgb)?;
    Ok(out)
}

/// ICO entry data for a `t` px image: 32-bit BGRA DIB (height doubled, empty AND mask).
fn dib(px: &[u32], t: u32) -> Vec<u8> {
    let mut d = Vec::new();
    for v in [40u32, t, 2 * t] {
        d.extend(v.to_le_bytes());
    }
    d.extend(1u16.to_le_bytes()); // planes
    d.extend(32u16.to_le_bytes()); // bit count
    d.extend([0u8; 24]); // compression, size, resolution, colours
    for row in px.chunks(t as usize).rev() {
        for p in row {
            d.extend([*p as u8, (p >> 8) as u8, (p >> 16) as u8, (p >> 24) as u8]);
        }
    }
    d.extend(vec![0u8; (t.div_ceil(32) * 4 * t) as usize]); // AND mask
    d
}

fn ico(mark: &logo::Mark) -> Res<Vec<u8>> {
    let mut images = Vec::new();
    for t in ICO_SIZES {
        let px = logo::render(mark, t).ok_or("no logo grid for this size")?;
        images.push(if t == 256 {
            png_rgba(&px, t, t)?
        } else {
            dib(&px, t)
        });
    }
    let mut out = vec![0, 0, 1, 0];
    out.extend((ICO_SIZES.len() as u16).to_le_bytes());
    let mut off = 6 + 16 * ICO_SIZES.len();
    for (t, img) in ICO_SIZES.iter().zip(&images) {
        let b = if *t == 256 { 0 } else { *t as u8 };
        out.extend([b, b, 0, 0]);
        out.extend(1u16.to_le_bytes());
        out.extend(32u16.to_le_bytes());
        out.extend((img.len() as u32).to_le_bytes());
        out.extend((off as u32).to_le_bytes());
        off += img.len();
    }
    for img in images {
        out.extend(img);
    }
    Ok(out)
}

fn run() -> Res<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let marks = logo::parse(logo::LOGO)?;
    let mark = marks.first().ok_or("logo.txt has no mark")?;
    fs::write(root.join("assets/app.ico"), ico(mark)?)?;
    let big = logo::render(mark, 256).ok_or("no 256 px render")?;
    fs::write(
        root.join("assets/brand/logo-256.png"),
        png_rgba(&big, 256, 256)?,
    )?;
    fs::write(
        root.join("assets/brand/social-preview.png"),
        social_preview(mark)?,
    )?;
    // Inno Setup picks the best file for the DPI: 100 %, 150 %, 200 % (large 164x314, small 58x58).
    for (dpi, k) in [(100, 100), (150, 150), (200, 200)] {
        let small = logo::render(mark, 58 * k / 100).ok_or("no small wizard render")?;
        let t = 58 * k / 100;
        fs::write(
            root.join(format!("assets/brand/wizard-small-{dpi}.png")),
            png_rgba(&small, t, t)?,
        )?;
        fs::write(
            root.join(format!("assets/brand/wizard-large-{dpi}.png")),
            wizard_large(mark, 164 * k / 100, 314 * k / 100)?,
        )?;
    }
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("make_logo: {e}");
        std::process::exit(1);
    }
}
