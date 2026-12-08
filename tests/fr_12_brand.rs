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

#[test]
fn fr_12_ac3_readme_local_images_exist() {
    let root = env!("CARGO_MANIFEST_DIR");
    let readme = std::fs::read_to_string(format!("{root}/README.md")).expect("read README");
    let mut found = 0;
    for marker in ["](", "src=\""] {
        let end = if marker == "](" { ')' } else { '"' };
        for part in readme.split(marker).skip(1) {
            let path = part.split(end).next().unwrap_or("");
            if path.starts_with("http") || !path.contains('.') || path.contains(' ') {
                continue; // links to web pages and plain text in parentheses
            }
            if [".png", ".jpg", ".jpeg", ".gif", ".svg"]
                .iter()
                .any(|e| path.ends_with(e))
            {
                found += 1;
                assert!(
                    std::path::Path::new(&format!("{root}/{path}")).exists(),
                    "README image missing: {path}"
                );
            }
        }
    }
    assert!(
        found >= 2,
        "expected the logo and the banner, found {found}"
    );
}

#[test]
fn fr_14_ac2_wizard_small_sizes() {
    for (dpi, t) in [(100, 58), (150, 87), (200, 116)] {
        assert_eq!(png_size(&format!("wizard-small-{dpi}.png")), (t, t));
    }
}

#[test]
fn fr_14_ac2_wizard_large_sizes() {
    for (dpi, size) in [(100, (164, 314)), (150, (246, 471)), (200, (328, 628))] {
        assert_eq!(png_size(&format!("wizard-large-{dpi}.png")), size);
    }
}
