//! Text to icon: pure formatting and sizing plus GDI drawing. Self-contained (only `std` and
//! `windows`) because it is also compiled into `examples/dump_icons.rs`; no `crate::` imports here.

use windows::Win32::Foundation::{COLORREF, E_FAIL, E_INVALIDARG, RECT};
use windows::Win32::Graphics::Gdi::{
    ANTIALIASED_QUALITY, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateBitmap, CreateCompatibleDC,
    CreateDIBSection, CreateFontIndirectW, DEFAULT_CHARSET, DIB_RGB_COLORS, DT_CENTER, DT_NOPREFIX,
    DT_SINGLELINE, DT_VCENTER, DeleteDC, DeleteObject, DrawTextW, FW_BOLD, GdiFlush, GetTextFaceW,
    HBITMAP, HDC, HGDIOBJ, LOGFONTW, SelectObject, SetBkMode, SetTextColor, TRANSPARENT,
};
use windows::Win32::UI::WindowsAndMessaging::{CreateIconIndirect, DestroyIcon, HICON, ICONINFO};
use windows::core::Result;

/// Shown when a source has no value. Kept here (not in `text.rs`) so the example can compile this file alone.
pub const NO_VALUE: &str = "–";

/// Font height as a share of the icon size, in 1/8ths, for one character and for two or more.
const HEIGHT_EIGHTHS_1: i32 = 7;
const HEIGHT_EIGHTHS_N: i32 = 6;
/// With 3 or more characters the glyphs are condensed to `size / WIDTH_DIVISOR` average width.
const WIDTH_DIVISOR: i32 = 3;
/// Not user tunables; settings arrive at stage 8.
const FONT_FACE: &str = "Segoe UI";
const FONT_WEIGHT: i32 = FW_BOLD.0 as i32;

pub fn format_value(v: Option<u32>) -> String {
    v.map_or_else(|| NO_VALUE.to_string(), |n| n.to_string())
}

/// Pixel height of the font for `chars` characters in a `size` px icon.
pub fn font_height(chars: usize, size: i32) -> i32 {
    let eighths = if chars <= 1 {
        HEIGHT_EIGHTHS_1
    } else {
        HEIGHT_EIGHTHS_N
    };
    (size * eighths / 8).clamp(1, size.max(1))
}

/// `LOGFONTW.lfWidth` for `chars` characters; 0 means the font's default width.
pub fn font_width(chars: usize, size: i32) -> i32 {
    if chars >= 3 { size / WIDTH_DIVISOR } else { 0 }
}

/// Owned `HICON`; destroyed on drop.
pub struct OwnedIcon(HICON);

impl OwnedIcon {
    /// Raw handle; still owned by `self`.
    pub fn handle(&self) -> HICON {
        self.0
    }
}

impl Drop for OwnedIcon {
    fn drop(&mut self) {
        // SAFETY: the handle is an owned copy and is destroyed exactly once.
        unsafe {
            let _ = DestroyIcon(self.0);
        }
    }
}

/// Memory DC, deleted on drop.
struct Dc(HDC);
impl Drop for Dc {
    fn drop(&mut self) {
        // SAFETY: created by us, deleted once, after its selections are restored.
        unsafe {
            let _ = DeleteDC(self.0);
        }
    }
}

/// GDI object (bitmap, font), deleted on drop. Must not be selected into a DC at that point.
struct Gdi(HGDIOBJ);
impl Drop for Gdi {
    fn drop(&mut self) {
        // SAFETY: owned object, deleted once.
        unsafe {
            let _ = DeleteObject(self.0);
        }
    }
}

/// Selects an object into a DC and restores the previous one on drop.
struct Selected(HDC, HGDIOBJ);
impl Selected {
    fn new(dc: &Dc, obj: &Gdi) -> Selected {
        // SAFETY: valid DC and object; the previous object is put back in `drop`.
        Selected(dc.0, unsafe { SelectObject(dc.0, obj.0) })
    }
}
impl Drop for Selected {
    fn drop(&mut self) {
        // SAFETY: restores the object that was selected before.
        unsafe {
            SelectObject(self.0, self.1);
        }
    }
}

/// 32-bit top-down DIB section of `size`x`size`; also returns a pointer to its pixels.
fn dib(size: i32) -> Result<(Gdi, *mut u32)> {
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: size,
            biHeight: -size, // top-down
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut bits = std::ptr::null_mut();
    // SAFETY: `info` is a valid header; `bits` receives the pixel pointer owned by the bitmap.
    let bmp = unsafe { CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut bits, None, 0)? };
    Ok((Gdi(bmp.into()), bits.cast()))
}

/// ARGB pixels (row-major, `size`x`size`) of `text` in `color` (0xRRGGBB), alpha = brightness.
#[cfg_attr(not(test), allow(dead_code))]
pub fn pixels(text: &str, size: i32, color: u32) -> Result<Vec<u32>> {
    let chars = text.chars().count();
    let (height, width) = (font_height(chars, size), font_width(chars, size));
    gdi_pixels(
        text,
        size,
        color,
        (FONT_FACE, FONT_WEIGHT, height, width),
        false,
    )
}

/// As `pixels` with an explicit font `(face, weight, em height, width)`. With `strict`, fails when
/// GDI would substitute another face. Temporary: only the `--font-compare` debug flag uses it.
#[allow(dead_code)]
pub fn pixels_font(
    text: &str,
    size: i32,
    color: u32,
    font: (&str, i32, i32, i32),
) -> Result<Vec<u32>> {
    gdi_pixels(text, size, color, font, true)
}

fn gdi_pixels(
    text: &str,
    size: i32,
    color: u32,
    (face_name, weight, height, width): (&str, i32, i32, i32),
    strict: bool,
) -> Result<Vec<u32>> {
    if size <= 0 {
        return Err(E_INVALIDARG.into());
    }
    let mut face = [0u16; 32];
    for (d, s) in face.iter_mut().zip(face_name.encode_utf16()) {
        *d = s;
    }
    let logfont = LOGFONTW {
        lfHeight: -height,
        lfWidth: width,
        lfWeight: weight,
        lfCharSet: DEFAULT_CHARSET,
        lfQuality: ANTIALIASED_QUALITY,
        lfFaceName: face,
        ..Default::default()
    };
    // Locals drop in reverse order: selections are undone before the objects and the DC go.
    // SAFETY: plain GDI creation; every handle goes into a guard right away.
    let dc = Dc(unsafe { CreateCompatibleDC(None) });
    if dc.0.is_invalid() {
        return Err(windows::core::Error::from_thread());
    }
    let (bmp, bits) = dib(size)?;
    // SAFETY: `logfont` is a valid LOGFONTW.
    let font = unsafe { CreateFontIndirectW(&logfont) };
    if font.is_invalid() {
        return Err(windows::core::Error::from_thread());
    }
    let font = Gdi(font.into());
    let _bmp_sel = Selected::new(&dc, &bmp);
    let _font_sel = Selected::new(&dc, &font);
    if strict {
        let mut got = [0u16; 64];
        // SAFETY: valid DC with the font selected; `got` is a writable buffer.
        let n = unsafe { GetTextFaceW(dc.0, Some(&mut got)) };
        let got = String::from_utf16_lossy(&got[..(n.max(1) - 1) as usize]);
        if !got.eq_ignore_ascii_case(face_name) {
            return Err(E_FAIL.into());
        }
    }
    let n = (size * size) as usize;
    // SAFETY: the DIB holds `n` u32 pixels and lives until the end of this function.
    unsafe { std::ptr::write_bytes(bits, 0, n) };
    let mut wide: Vec<u16> = text.encode_utf16().collect();
    let mut rect = RECT {
        left: 0,
        top: 0,
        right: size,
        bottom: size,
    };
    // SAFETY: valid DC with our font and bitmap selected; `wide` and `rect` outlive the call.
    unsafe {
        SetBkMode(dc.0, TRANSPARENT);
        SetTextColor(dc.0, COLORREF(0x00FF_FFFF));
        DrawTextW(
            dc.0,
            &mut wide,
            &mut rect,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
        );
    }
    // SAFETY: flushes GDI's batch so the DIB bits are final before we read them.
    unsafe {
        let _ = GdiFlush();
    }
    // SAFETY: as above; white on black, so each channel equals the brightness.
    let gray: Vec<u32> = unsafe { std::slice::from_raw_parts(bits, n) }
        .iter()
        .map(|p| p & 0xFF)
        .collect();
    Ok(to_argb(&center_rows(&gray, size as usize), color))
}

/// Moves the lit rows so the ink is vertically centred: `DrawTextW` centres the line box, which
/// leaves digits and especially «–» off-centre.
pub fn center_rows(gray: &[u32], size: usize) -> Vec<u32> {
    let lit = |r: &usize| gray[r * size..(r + 1) * size].iter().any(|&g| g != 0);
    let (Some(top), Some(bottom)) = ((0..size).find(lit), (0..size).rfind(lit)) else {
        return gray.to_vec();
    };
    let shift = (size as isize - 1 - top as isize - bottom as isize).div_euclid(2);
    let mut out = vec![0; gray.len()];
    for r in top..=bottom {
        let dst = (r as isize + shift) as usize;
        out[dst * size..(dst + 1) * size].copy_from_slice(&gray[r * size..(r + 1) * size]);
    }
    out
}

/// Alpha = brightness, RGB = `color` (0xRRGGBB). Straight (non-premultiplied) alpha.
pub fn to_argb(gray: &[u32], color: u32) -> Vec<u32> {
    gray.iter()
        .map(|g| ((g & 0xFF) << 24) | (color & 0x00FF_FFFF))
        .collect()
}

/// 1 bpp AND mask, WORD-aligned rows: bit 0 (opaque) where alpha > 0, 1 (transparent) elsewhere.
pub fn and_mask(argb: &[u32], size: usize) -> Vec<u8> {
    let stride = size.div_ceil(16) * 2;
    let mut out = vec![0xFFu8; stride * size];
    for (i, p) in argb.iter().enumerate() {
        if p >> 24 != 0 {
            out[(i / size) * stride + (i % size) / 8] &= !(0x80u8 >> (i % size % 8));
        }
    }
    out
}

/// Opaque composite of icon pixels (straight alpha, 0xAARRGGBB) over the solid colour `bg` (0xRRGGBB).
#[cfg_attr(not(test), allow(dead_code))] // example only
pub fn on_background(argb: &[u32], bg: u32) -> Vec<u32> {
    argb.iter()
        .map(|p| {
            let a = p >> 24;
            let ch = |shift: u32| {
                let (s, d) = ((p >> shift) & 0xFF, (bg >> shift) & 0xFF);
                (s * a + d * (255 - a) + 127) / 255
            };
            0xFF00_0000 | (ch(16) << 16) | (ch(8) << 8) | ch(0)
        })
        .collect()
}

/// Nearest-neighbour upscale of a `size`x`size` image by an integer `factor`.
#[cfg_attr(not(test), allow(dead_code))] // example only
pub fn scale_nearest(pixels: &[u32], size: usize, factor: usize) -> Vec<u32> {
    let n = size * factor;
    (0..n * n)
        .map(|i| pixels[(i / n / factor) * size + (i % n) / factor])
        .collect()
}

/// Draws `text` into a `size` px icon in `color` (0xRRGGBB).
#[cfg_attr(not(test), allow(dead_code))]
pub fn icon(text: &str, size: i32, color: u32) -> Result<OwnedIcon> {
    icon_from_pixels(&pixels(text, size, color)?, size)
}

/// Icon from ready ARGB pixels (`size`x`size`, straight alpha).
pub fn icon_from_pixels(argb: &[u32], size: i32) -> Result<OwnedIcon> {
    let (color_bmp, bits) = dib(size)?;
    // SAFETY: the DIB holds `argb.len()` u32 pixels.
    unsafe { std::ptr::copy_nonoverlapping(argb.as_ptr(), bits, argb.len()) };
    // Straight alpha, top-down 32 bpp colour DIB plus an initialised AND mask, as in the
    // "Creating an Alpha Blended Cursor" sample (learn.microsoft.com, menurc/using-cursors).
    let and = and_mask(argb, size as usize);
    // SAFETY: `and` holds `size` rows of WORD-aligned 1 bpp data; CreateBitmap copies it.
    let mask = unsafe { CreateBitmap(size, size, 1, 1, Some(and.as_ptr().cast())) };
    if mask.is_invalid() {
        return Err(windows::core::Error::from_thread());
    }
    let mask = Gdi(mask.into());
    let info = ICONINFO {
        fIcon: true.into(),
        xHotspot: 0,
        yHotspot: 0,
        hbmMask: HBITMAP(mask.0.0),
        hbmColor: HBITMAP(color_bmp.0.0),
    };
    // SAFETY: both bitmaps are valid; the icon keeps its own copies, ours are freed by the guards.
    Ok(OwnedIcon(unsafe { CreateIconIndirect(&info)? }))
}

/// GDI tests share one process (the leak test counts process-wide objects), so they take this lock.
#[cfg(test)]
pub fn gdi_lock() -> std::sync::MutexGuard<'static, ()> {
    static GDI_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    GDI_LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::Graphics::Gdi::{BITMAP, GetObjectW};
    use windows::Win32::System::Threading::{GR_GDIOBJECTS, GetCurrentProcess, GetGuiResources};
    use windows::Win32::UI::WindowsAndMessaging::GetIconInfo;

    use super::gdi_lock as lock;

    fn free_info(info: &ICONINFO) {
        // SAFETY: bitmaps returned by GetIconInfo belong to the caller.
        unsafe {
            let _ = DeleteObject(info.hbmMask.into());
            let _ = DeleteObject(info.hbmColor.into());
        }
    }

    #[test]
    fn fr_1_2_owned_icon_destroyed_on_drop() {
        let _g = lock();
        let icon = icon("1", 16, 0xFF_FFFF).expect("icon");
        let raw = icon.handle();
        let mut info = ICONINFO::default();
        // SAFETY: valid handle, valid out pointer.
        assert!(unsafe { GetIconInfo(raw, &mut info) }.is_ok());
        free_info(&info);
        drop(icon);
        // SAFETY: the stale handle is only passed to an API that validates it.
        assert!(unsafe { GetIconInfo(raw, &mut info) }.is_err());
    }

    #[test]
    fn fr_2_ac1_format_value() {
        for (v, s) in [(0, "0"), (7, "7"), (42, "42"), (99, "99"), (100, "100")] {
            assert_eq!(format_value(Some(v)), s);
        }
        assert_eq!(format_value(None), "–");
    }

    #[test]
    fn fr_2_ac2_font_height() {
        let expected = [
            ((1, 16), 14),
            ((2, 16), 12),
            ((3, 16), 12),
            ((1, 32), 28),
            ((2, 32), 24),
            ((3, 32), 24),
        ];
        for ((chars, size), h) in expected {
            let got = font_height(chars, size);
            assert_eq!(got, h, "chars={chars} size={size}");
            assert!((1..=size).contains(&got));
        }
        for size in [16, 32] {
            assert!(font_height(2, size) <= font_height(1, size));
            assert!(font_height(3, size) <= font_height(2, size));
        }
        for chars in 1..=3 {
            assert!(font_height(chars, 32) > font_height(chars, 16));
        }
        assert_eq!(font_width(2, 16), 0);
        assert_eq!(font_width(3, 16), 5);
    }

    #[test]
    fn fr_2_ac6_alpha_is_brightness() {
        let out = to_argb(&[0, 255, 128], 0x0012_3456);
        assert_eq!(out, [0x0012_3456, 0xFF12_3456, 0x8012_3456]);
    }

    #[test]
    fn fr_2_ink_centered_vertically() {
        // 1 lit row at the bottom of 4 rows moves to row 1 (rows 0..4, centre between 1 and 2).
        let mut g = vec![0; 16];
        g[12..16].fill(255);
        let out = center_rows(&g, 4);
        assert_eq!(out[4..8], [255; 4]);
        assert!(out[12..16].iter().all(|&v| v == 0));
        assert_eq!(center_rows(&[0; 16], 4), vec![0; 16]);
    }

    #[test]
    fn fr_2_ac6_and_mask_marks_transparent_pixels() {
        // 2x2: opaque, transparent / transparent, opaque; rows padded to 2 bytes with 1s.
        let m = and_mask(&[0xFF00_0000, 0, 0, 0x0100_0000], 2);
        assert_eq!(m, [0x7F, 0xFF, 0xBF, 0xFF]);
    }

    #[test]
    fn fr_2_ac4_on_background() {
        let out = on_background(&[0x0011_2233, 0xFFAA_BBCC, 0x80FF_FFFF], 0x0000_0000);
        assert_eq!(out[0], 0xFF00_0000);
        assert_eq!(out[1], 0xFFAA_BBCC);
        assert_eq!(out[2], 0xFF80_8080);
        assert!(out.iter().all(|p| p >> 24 == 0xFF));
    }

    #[test]
    fn fr_2_ac4_scale_nearest() {
        let src = [1, 2, 3, 4];
        let out = scale_nearest(&src, 2, 8);
        assert_eq!(out.len(), 16 * 16);
        for y in 0..16 {
            for x in 0..16 {
                assert_eq!(out[y * 16 + x], src[(y / 8) * 2 + x / 8]);
            }
        }
    }

    #[test]
    fn fr_2_ac6_non_positive_size_is_rejected() {
        assert!(pixels("1", 0, 0xFF_FFFF).is_err());
        assert!(icon("1", -1, 0xFF_FFFF).is_err());
    }

    #[test]
    fn fr_2_ac6_text_is_drawn() {
        let _g = lock();
        let px = pixels("42", 24, 0xFFFFFF).expect("pixels");
        assert_eq!(px.len(), 24 * 24);
        assert!(px.iter().any(|p| p >> 24 > 0x80));
        assert!(px.iter().any(|p| p >> 24 == 0));
    }

    #[test]
    fn fr_2_ac6_icon_has_requested_size() {
        let _g = lock();
        let icon = icon("42", 24, 0xFFFFFF).expect("icon");
        let mut info = ICONINFO::default();
        // SAFETY: valid handle and out pointers; bitmaps freed afterwards.
        unsafe {
            GetIconInfo(icon.handle(), &mut info).expect("info");
            let mut bm = BITMAP::default();
            let n = GetObjectW(
                info.hbmColor.into(),
                size_of::<BITMAP>() as i32,
                Some((&mut bm as *mut BITMAP).cast()),
            );
            free_info(&info);
            assert!(n > 0);
            assert_eq!((bm.bmWidth, bm.bmHeight), (24, 24));
        }
    }

    #[test]
    fn fr_2_ac3_no_gdi_leak_over_10000_icons() {
        let _g = lock();
        let count = || {
            // SAFETY: the current-process pseudo-handle is always valid.
            unsafe { GetGuiResources(GetCurrentProcess(), GR_GDIOBJECTS) }
        };
        drop(icon("42", 16, 0xFFFFFF).expect("warm-up"));
        let before = count();
        for _ in 0..10_000 {
            drop(icon("42", 16, 0xFFFFFF).expect("icon"));
        }
        assert_eq!(count(), before);
    }
}
