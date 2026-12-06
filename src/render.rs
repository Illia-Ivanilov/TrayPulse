//! Text to icon: formatting, the pixel font to ARGB pixels, and the GDI parts that turn pixels
//! into an `HICON`. Self-contained (only `std`, `windows` and `crate::font`) because it is also
//! compiled into `examples/dump_icons.rs`, which declares `mod font` too.

use crate::font;
use windows::Win32::Foundation::E_INVALIDARG;
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateBitmap, CreateDIBSection, DIB_RGB_COLORS,
    DeleteObject, HBITMAP, HGDIOBJ,
};
use windows::Win32::UI::WindowsAndMessaging::{CreateIconIndirect, DestroyIcon, HICON, ICONINFO};
use windows::core::Result;

/// Shown when a source has no value. Kept here (not in `text.rs`) so the example can compile this file alone.
pub const NO_VALUE: &str = "–";

pub fn format_value(v: Option<u32>) -> String {
    v.map_or_else(|| NO_VALUE.to_string(), |n| n.to_string())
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

/// GDI object (bitmap), deleted on drop.
struct Gdi(HGDIOBJ);
impl Drop for Gdi {
    fn drop(&mut self) {
        // SAFETY: owned object, deleted once.
        unsafe {
            let _ = DeleteObject(self.0);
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

/// ARGB pixels (row-major, `size`x`size`) of `text` in `color` (0xRRGGBB) in the pixel font:
/// a lit pixel is opaque, every other one fully transparent. Sizes below `font::MIN_SIZE` are an error.
pub fn pixels(text: &str, size: i32, color: u32) -> Result<Vec<u32>> {
    let canvas = u32::try_from(size).map_err(|_| E_INVALIDARG)?;
    if canvas < font::MIN_SIZE {
        return Err(E_INVALIDARG.into());
    }
    let glyphs = font::layout(text, canvas);
    let mut out = vec![0; (glyphs.size * glyphs.size) as usize];
    for (x, y) in glyphs.pixels {
        out[(y * glyphs.size + x) as usize] = 0xFF00_0000 | (color & 0x00FF_FFFF);
    }
    Ok(out)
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
#[cfg_attr(not(test), allow(dead_code))] // used only by examples/dump_icons.rs and tests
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
#[cfg_attr(not(test), allow(dead_code))] // used only by examples/dump_icons.rs and tests
pub fn scale_nearest(pixels: &[u32], size: usize, factor: usize) -> Vec<u32> {
    let n = size * factor;
    (0..n * n)
        .map(|i| pixels[(i / n / factor) * size + (i % n) / factor])
        .collect()
}

/// Straight-alpha ARGB to premultiplied: each colour channel `c * a / 255`, rounded; alpha kept.
#[cfg_attr(not(test), allow(dead_code))] // used by the menu bitmaps in the binary only
pub fn premultiply(argb: &[u32]) -> Vec<u32> {
    argb.iter()
        .map(|p| {
            let a = p >> 24;
            let ch = |shift: u32| (((p >> shift) & 0xFF) * a + 127) / 255;
            (a << 24) | (ch(16) << 16) | (ch(8) << 8) | ch(0)
        })
        .collect()
}

/// Owned `HBITMAP` (32 bpp DIB section); deleted on drop. A menu does not own its bitmaps.
#[cfg_attr(not(test), allow(dead_code))] // used by the menu bitmaps in the binary only
pub struct OwnedBitmap(Gdi);

#[cfg_attr(not(test), allow(dead_code))] // used by the menu bitmaps in the binary only
impl OwnedBitmap {
    /// Raw handle; still owned by `self`.
    pub fn handle(&self) -> HBITMAP {
        HBITMAP((self.0).0.0)
    }
}

/// Bitmap for a menu item from straight-alpha ARGB (`size`x`size`): premultiplied, top-down.
#[cfg_attr(not(test), allow(dead_code))] // used by the menu bitmaps in the binary only
pub fn bitmap_from_pixels(argb: &[u32], size: i32) -> Result<OwnedBitmap> {
    let n = usize::try_from(size).map_err(|_| E_INVALIDARG)?;
    if n == 0 || argb.len() != n * n {
        return Err(E_INVALIDARG.into());
    }
    let (bmp, bits) = dib(size)?;
    let px = premultiply(argb);
    // SAFETY: the DIB holds `size * size` u32 pixels, `px` has exactly that many.
    unsafe { std::ptr::copy_nonoverlapping(px.as_ptr(), bits, px.len()) };
    Ok(OwnedBitmap(bmp))
}

/// Draws `text` into a `size` px icon in `color` (0xRRGGBB).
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
    fn fr_2_ac2_every_value_fits_every_size() {
        // «0»…«199» and «–» fit the canvas at every set size and at scaled sizes.
        let mut texts: Vec<String> = (0..=199).map(|n: u32| n.to_string()).collect();
        texts.push(NO_VALUE.to_string());
        for size in [16, 20, 24, 28, 32, 40, 48, 64] {
            for t in &texts {
                let px = pixels(t, size, 0xFF_FFFF).expect("pixels");
                assert_eq!(px.len(), (size * size) as usize);
                assert!(px.iter().any(|p| p >> 24 != 0), "{t} at {size} is empty");
            }
        }
    }

    #[test]
    fn fr_2_ac6_alpha_is_on_or_off() {
        for (text, size) in [("42", 16), ("100", 16), ("199", 32), ("–", 24)] {
            let px = pixels(text, size, 0x12_3456).expect("pixels");
            assert!(
                px.iter().all(|&p| p == 0 || p == 0xFF12_3456),
                "{text} at {size}"
            );
            assert!(px.iter().any(|&p| p != 0));
        }
    }

    #[test]
    fn fr_2_ac6_below_the_smallest_set_is_an_error() {
        assert!(pixels("1", 15, 0xFF_FFFF).is_err());
        assert!(icon("1", 15, 0xFF_FFFF).is_err());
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
    fn fr_13_ac3_premultiply() {
        let out = premultiply(&[0x00FF_FFFF, 0xFF12_3456, 0x80FF_8040, 0x01FF_FFFF]);
        assert_eq!(out[0], 0);
        assert_eq!(out[1], 0xFF12_3456);
        assert_eq!(out[2], 0x8080_4020);
        for (p, q) in out.iter().zip([0, 0xFF12_3456, 0x80FF_8040, 0x01FF_FFFF]) {
            let a = p >> 24;
            assert_eq!(a, q >> 24);
            assert!([16, 8, 0].iter().all(|s| (p >> s) & 0xFF <= a));
        }
    }

    #[test]
    fn fr_13_ac3_bitmap_is_32bpp_dib_section() {
        use windows::Win32::Graphics::Gdi::DIBSECTION;
        let _g = lock();
        let src: Vec<u32> = (0..16 * 16)
            .map(|i| (i % 256) << 24 | 0x00FF_8040)
            .collect();
        let bmp = bitmap_from_pixels(&src, 16).expect("bitmap");
        let mut ds = DIBSECTION::default();
        // SAFETY: valid handle and out pointer of the size passed.
        let n = unsafe {
            GetObjectW(
                bmp.handle().into(),
                size_of::<DIBSECTION>() as i32,
                Some((&mut ds as *mut DIBSECTION).cast()),
            )
        };
        assert_eq!(n, size_of::<DIBSECTION>() as i32);
        let b = ds.dsBm;
        assert_eq!((b.bmBitsPixel, b.bmWidth, b.bmHeight), (32, 16, 16));
        // SAFETY: the DIB section owns `16 * 16` u32 pixels at `bmBits`.
        let got = unsafe { std::slice::from_raw_parts(b.bmBits.cast::<u32>(), 256) };
        assert_eq!(got, premultiply(&src));
        assert!(bitmap_from_pixels(&src, 15).is_err());
    }

    #[test]
    fn fr_13_ac3_no_gdi_leak_over_10000_bitmaps() {
        let _g = lock();
        let count = || {
            // SAFETY: the current-process pseudo-handle is always valid.
            unsafe { GetGuiResources(GetCurrentProcess(), GR_GDIOBJECTS) }
        };
        let px = vec![0x80FF_FFFF; 16 * 16];
        drop(bitmap_from_pixels(&px, 16).expect("warm-up"));
        let before = count();
        for _ in 0..10_000 {
            drop(bitmap_from_pixels(&px, 16).expect("bitmap"));
        }
        assert_eq!(count(), before);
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
