//! FR-9 AC1 (asset part): `assets/app.ico` lists the six sizes and every entry lies inside the file.
#![allow(clippy::unwrap_used)]

#[test]
fn fr_9_ac1_ico_header_lists_sizes_inside_file() {
    let ico = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/app.ico")).unwrap();
    assert_eq!(ico[..4], [0, 0, 1, 0], "ICONDIR: reserved 0, type 1");
    let count = u16::from_le_bytes([ico[4], ico[5]]) as usize;
    let mut sizes = Vec::new();
    for i in 0..count {
        let e = &ico[6 + 16 * i..6 + 16 * (i + 1)];
        sizes.push(if e[0] == 0 { 256 } else { e[0] as u32 });
        let len = u32::from_le_bytes([e[8], e[9], e[10], e[11]]) as usize;
        let off = u32::from_le_bytes([e[12], e[13], e[14], e[15]]) as usize;
        assert!(len > 0 && off >= 6 + 16 * count && off + len <= ico.len());
    }
    assert_eq!(sizes, [16, 20, 24, 32, 48, 256]);
}
