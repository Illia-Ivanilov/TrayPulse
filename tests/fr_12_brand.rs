//! FR-12 AC3 (asset part): the brand PNGs exist with the sizes the README and GitHub expect.

/// Width and height from the IHDR chunk (bytes 16..24), after checking the PNG signature.
fn png_size(file: &str) -> (u32, u32) {
    let png = std::fs::read(format!(
        "{}/assets/brand/{file}",
        env!("CARGO_MANIFEST_DIR")
    ))
    .expect("read brand png");
    assert_eq!(png[..8], [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]);
    let u32_at = |i: usize| u32::from_be_bytes([png[i], png[i + 1], png[i + 2], png[i + 3]]);
    (u32_at(16), u32_at(20))
}

#[test]
fn fr_12_ac3_logo_png_is_256_square() {
    assert_eq!(png_size("logo-256.png"), (256, 256));
}

#[test]
fn fr_12_ac3_social_preview_is_1280_by_640() {
    assert_eq!(png_size("social-preview.png"), (1280, 640));
}
