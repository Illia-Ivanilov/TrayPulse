//! FR-9 AC1 / FR-12 AC2 (asset part): `assets/app.ico` lists the seven sizes, every entry lies
//! inside the file, 16..64 px are 32-bit BGRA DIBs with real alpha, 256 px is a PNG.

#[test]
fn fr_9_ac1_ico_header_lists_sizes_inside_file() {
    let ico = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/app.ico"))
        .expect("read assets/app.ico");
    assert_eq!(ico[..4], [0, 0, 1, 0], "ICONDIR: reserved 0, type 1");
    let count = u16::from_le_bytes([ico[4], ico[5]]) as usize;
    let u16_at = |e: &[u8], i: usize| u16::from_le_bytes([e[i], e[i + 1]]);
    let u32_at = |e: &[u8], i: usize| u32::from_le_bytes([e[i], e[i + 1], e[i + 2], e[i + 3]]);
    let mut sizes = Vec::new();
    for i in 0..count {
        let e = &ico[6 + 16 * i..6 + 16 * (i + 1)];
        let size = if e[0] == 0 { 256 } else { u32::from(e[0]) };
        sizes.push(size);
        let (len, off) = (u32_at(e, 8) as usize, u32_at(e, 12) as usize);
        assert!(len > 0 && off >= 6 + 16 * count && off + len <= ico.len());
        assert_eq!((u16_at(e, 4), u16_at(e, 6)), (1, 32), "planes, bit count");
        let data = &ico[off..off + len];
        if size == 256 {
            assert_eq!(data[..8], [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]);
            continue;
        }
        assert_eq!(u32_at(data, 0), 40, "biSize");
        assert_eq!(u16_at(data, 14), 32, "biBitCount");
        assert_eq!(u32_at(data, 8), 2 * size, "biHeight");
        if size == 16 {
            let alphas: Vec<u8> = data[40..40 + 16 * 16 * 4].chunks(4).map(|p| p[3]).collect();
            assert!(
                alphas.contains(&0) && alphas.contains(&255),
                "alpha present"
            );
        }
    }
    assert_eq!(sizes, [16, 20, 24, 32, 48, 64, 256]);
}
