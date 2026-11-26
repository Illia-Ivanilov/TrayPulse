//! Writes the placeholder exe icon `assets/app.ico` (white "TP" on a coloured square, PNG entries).
//! Run once by hand (`cargo run --example make_ico`) and commit the result; the build never runs it.

#[allow(dead_code)]
#[path = "../src/render.rs"]
mod render;

const SIZES: [i32; 6] = [16, 20, 24, 32, 48, 256];
const WHITE: u32 = 0xFFFFFF;
const BACKGROUND: u32 = 0x2D6CDF;

fn png_bytes(px: &[u32], size: u32) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let mut out = Vec::new();
    let mut enc = png::Encoder::new(&mut out, size, size);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    let rgba: Vec<u8> = px
        .iter()
        .flat_map(|p| [(p >> 16) as u8, (p >> 8) as u8, *p as u8, 0xFF])
        .collect();
    enc.write_header()?.write_image_data(&rgba)?;
    Ok(out)
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let mut images = Vec::new();
    for size in SIZES {
        let glyph = render::pixels("TP", size, WHITE).map_err(|e| e.to_string())?;
        images.push(png_bytes(
            &render::on_background(&glyph, BACKGROUND),
            size as u32,
        )?);
    }
    // ICONDIR: reserved 0, type 1 (icon), count; then one 16-byte ICONDIRENTRY per image.
    let mut ico = vec![0, 0, 1, 0, SIZES.len() as u8, 0];
    let mut offset = 6 + 16 * SIZES.len();
    for (size, img) in SIZES.iter().zip(&images) {
        let dim = if *size >= 256 { 0 } else { *size as u8 }; // 0 means 256
        ico.extend([dim, dim, 0, 0, 1, 0, 32, 0]);
        ico.extend((img.len() as u32).to_le_bytes());
        ico.extend((offset as u32).to_le_bytes());
        offset += img.len();
    }
    for img in &images {
        ico.extend(img);
    }
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/assets/app.ico");
    std::fs::create_dir_all(concat!(env!("CARGO_MANIFEST_DIR"), "/assets"))?;
    std::fs::write(path, ico)?;
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("make_ico: {e}");
        std::process::exit(1);
    }
}
