//! TEMPORARY (debug builds only): `--font-compare` shows «42» and «100» in the tray in the pixel
//! font (16 px, both strokes) and in a system font, to choose by eye next to the clock. Removed
//! after the choice. Tooltips here are developer labels, not UI text.

use crate::{app, font, render, tray};
use render::OwnedIcon;
use std::cell::Cell;
use windows::Win32::Foundation::E_INVALIDARG;

/// First tray id of the comparison icons (the real ones use small ids).
pub const FIRST_ID: u32 = 200;
const TEXTS: [&str; 2] = ["42", "100"];
/// System fonts in order of preference (GDI face names); weight 600 = semibold.
const FACES: [&str; 2] = ["Segoe UI Variable Display", "Segoe UI"];
const WEIGHT: i32 = 600;
/// Target height of the digits as a share of the icon (middle of 70–75 %).
const DIGIT_SHARE: f64 = 0.725;

thread_local! {
    static COUNT: Cell<u32> = const { Cell::new(0) };
}

/// True while the comparison icons are shown (the normal state does not exist then).
pub fn active() -> bool {
    COUNT.get() > 0
}

/// Ids of the comparison icons.
pub fn ids() -> impl Iterator<Item = u32> {
    FIRST_ID..FIRST_ID + COUNT.get()
}

fn pixel_icon(si: usize, text: &str, size: i32, color: u32) -> windows::core::Result<OwnedIcon> {
    let g = font::layout_in(si, 1, text, size as u32).ok_or(E_INVALIDARG)?;
    let mut px = vec![0u32; (size * size) as usize];
    for (x, y) in g.pixels {
        px[(y as i32 * size + x as i32) as usize] = 0xFF00_0000 | color;
    }
    render::icon_from_pixels(&px, size)
}

/// Rows covered by lit pixels.
fn ink_height(px: &[u32], size: usize) -> usize {
    let lit = |r: &usize| px[r * size..(r + 1) * size].iter().any(|p| p >> 24 != 0);
    match ((0..size).find(lit), (0..size).rfind(lit)) {
        (Some(a), Some(b)) => b - a + 1,
        _ => 0,
    }
}

/// System-font icon: the first available face, em height tuned once so the ink is ~72 % of the icon.
fn system_icon(text: &str, size: i32, color: u32) -> windows::core::Result<(OwnedIcon, String)> {
    let width = if text.chars().count() >= 3 {
        size / 3
    } else {
        0
    };
    let mut last = windows::core::Error::from(E_INVALIDARG);
    for face in FACES {
        let draw = |em: i32| render::pixels_font(text, size, color, (face, WEIGHT, em, width));
        let attempt = draw(size).and_then(|first| {
            let ink = ink_height(&first, size as usize).max(1) as f64;
            let em = (f64::from(size) * (f64::from(size) * DIGIT_SHARE / ink)).round() as i32;
            draw(em.clamp(1, size * 2))
        });
        match attempt {
            Ok(px) => {
                let share = 100 * ink_height(&px, size as usize) / size as usize;
                return Ok((
                    render::icon_from_pixels(&px, size)?,
                    format!("{face} {share}%"),
                ));
            }
            Err(e) => last = e,
        }
    }
    Err(last)
}

/// The comparison icons with developer tooltips; also remembers how many there are.
pub fn icons() -> windows::core::Result<Vec<(OwnedIcon, String)>> {
    let style = app::current_style();
    let (size, color) = (style.size, style.color);
    let mut out = Vec::new();
    for text in TEXTS {
        for (si, name) in [(0, "16a 1px"), (1, "16b 2px")] {
            out.push((
                pixel_icon(si, text, size, color)?,
                format!("{text} pixel {name}"),
            ));
        }
        let (icon, face) = system_icon(text, size, color)?;
        out.push((icon, format!("{text} {face}")));
    }
    COUNT.set(out.len() as u32);
    Ok(out)
}

/// Adds every comparison icon to the tray.
pub fn add_all(hwnd: windows::Win32::Foundation::HWND, icons: &[(OwnedIcon, String)]) {
    for (id, (icon, tip)) in (FIRST_ID..).zip(icons) {
        if let Err(e) = tray::add(hwnd, id, icon, tip) {
            crate::log::log("ERROR", &e.to_string());
        }
    }
}
