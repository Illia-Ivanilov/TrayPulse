//! User-facing texts (Russian, see docs/decisions.md). No literals in logic code.

use crate::sources::mouse::MouseState;

/// Context menu item that quits the app.
pub const MENU_EXIT: &str = "Выход";

/// Context menu check items (spec wording).
pub const MENU_CPU: &str = "CPU";
pub const MENU_RAM: &str = "RAM";
pub const MENU_GPU: &str = "GPU";
pub const MENU_MOUSE: &str = "Мышь";
pub const MENU_TIMER: &str = "Таймер";
/// Submenus and radio items (FR-13).
pub const MENU_ICONS: &str = "Значки";
pub const MENU_VIEW: &str = "Вид";
pub const MENU_SHAPES: &str = "Фигуры";
pub const MENU_DIGITS: &str = "Цифры";
/// Opens a message box, but the text has no ellipsis (docs/decisions.md).
pub const MENU_ABOUT: &str = "О программе";
/// Shown when the tray icon size is below the smallest pixel grid.
pub const ICON_TOO_SMALL: &str = "Значок меньше 16 пикселей";
pub const MENU_AUTOSTART: &str = "Автозапуск";

/// Timer items of the context menu.
pub const MENU_STOPWATCH: &str = "Секундомер";
pub const MENU_RESET: &str = "Сброс";

/// Menu item that starts a countdown of `minutes`; it sits inside the «Таймер» submenu (Q-M5).
pub fn timer_item(minutes: u32) -> String {
    format!("{minutes} мин")
}

/// Caption of the «О программе» message box.
pub const ABOUT_CAPTION: &str = "О программе";

/// Body of the «О программе» message box; the URL is plain text.
pub fn about_text(version: &str, url: &str) -> String {
    format!(
        "TrayPulse {version}

Показывает загрузку CPU и RAM, температуру GPU, заряд мыши и таймер в системном трее.

{url}"
    )
}

/// Title of the end-of-countdown notification.
pub const NOTIFY_TITLE: &str = "Таймер";

/// Body of the end-of-countdown notification.
pub fn notify_body(minutes: u32) -> String {
    format!("Таймер на {minutes} мин завершён")
}

/// Tooltip of the CPU icon; `None` means no value yet.
pub fn cpu_tip(v: Option<u32>) -> String {
    match v {
        Some(p) => format!("CPU: {p} %"),
        None => format!("CPU: {}", crate::render::NO_VALUE),
    }
}

/// Tooltip of the RAM icon; sizes are tenths of GB, shown with a decimal comma.
pub fn ram_tip(load: Option<u32>, used_tenths: u64, total_tenths: u64) -> String {
    match load {
        Some(p) => format!(
            "RAM: {p} % ({},{} из {},{} ГБ)",
            used_tenths / 10,
            used_tenths % 10,
            total_tenths / 10,
            total_tenths % 10
        ),
        None => format!("RAM: {}", crate::render::NO_VALUE),
    }
}

/// Tooltip of the GPU icon; `None` means no value.
pub fn gpu_tip(v: Option<u32>) -> String {
    match v {
        Some(t) => format!("GPU: {t} °C"),
        None => format!("GPU: {}", crate::render::NO_VALUE),
    }
}

/// Tooltip of the mouse icon; `None` means the dongle was lost.
pub fn mouse_tip(s: Option<MouseState>) -> String {
    match s {
        Some(m) if !m.connected => "Мышь: спит".into(),
        Some(m) if m.charging => format!("Мышь: {}%, заряжается", m.percent),
        Some(m) => format!("Мышь: {}%", m.percent),
        None => format!("Мышь: {}", crate::render::NO_VALUE),
    }
}

const TIMER_LABEL: &str = "Таймер";
const STOPWATCH_LABEL: &str = "Секундомер";
const PAUSED_SUFFIX: &str = " (пауза)";

/// Tooltip of the timer icon; `clock` is the `m:ss` string.
pub fn timer_tip(stopwatch: bool, paused: bool, clock: &str) -> String {
    let label = if stopwatch {
        STOPWATCH_LABEL
    } else {
        TIMER_LABEL
    };
    let suffix = if paused { PAUSED_SUFFIX } else { "" };
    format!("{label}: {clock}{suffix}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sources::mem::tenths_of_gb;

    #[test]
    fn fr_13_ac4_about_text_has_name_version_url() {
        let t = about_text("0.1.0", "https://example.test/x");
        assert!(
            t.contains("TrayPulse") && t.contains("0.1.0") && t.contains("https://example.test/x")
        );
        assert!(env!("CARGO_PKG_REPOSITORY").starts_with("https://"));
        assert!(!env!("CARGO_PKG_VERSION").is_empty());
    }

    #[test]
    fn fr_13_ac4_no_browser_launch() {
        let needle = ["Shell", "Execute"].concat();
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut stack = vec![dir];
        while let Some(d) = stack.pop() {
            for e in std::fs::read_dir(d).expect("read_dir") {
                let p = e.expect("entry").path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    let s = std::fs::read_to_string(&p).expect("read");
                    assert!(!s.contains(&needle), "{}", p.display());
                }
            }
        }
    }
    #[test]
    fn fr_5_ac3_timer_tip_fits_sz_tip() {
        assert_eq!(timer_tip(true, false, "1:05"), "Секундомер: 1:05");
        assert_eq!(timer_tip(false, false, "24:59"), "Таймер: 24:59");
        assert_eq!(timer_tip(false, true, "24:59"), "Таймер: 24:59 (пауза)");
        let longest =
            crate::sources::timer::clock(std::time::Duration::from_secs(u64::MAX / 2), false);
        let tip = timer_tip(true, true, &longest);
        assert!(tip.encode_utf16().count() <= 127);
    }

    #[test]
    fn fr_5_ac5_notify_texts_fit() {
        assert!(NOTIFY_TITLE.encode_utf16().count() <= 63);
        assert!(notify_body(u32::MAX).encode_utf16().count() <= 255);
        assert_eq!(notify_body(25), "Таймер на 25 мин завершён");
    }

    #[test]
    fn fr_3_cpu_tip_format() {
        assert_eq!(cpu_tip(Some(7)), "CPU: 7 %");
        assert_eq!(cpu_tip(None), "CPU: –");
    }

    #[test]
    fn fr_7_mouse_tip_format() {
        let m = |percent, connected, charging| {
            Some(MouseState {
                connected,
                percent,
                charging,
            })
        };
        assert_eq!(mouse_tip(m(40, true, false)), "Мышь: 40%");
        assert_eq!(mouse_tip(m(100, true, true)), "Мышь: 100%, заряжается");
        assert_eq!(mouse_tip(m(40, false, true)), "Мышь: спит");
        assert_eq!(mouse_tip(None), "Мышь: –");
        assert!(mouse_tip(m(100, true, true)).encode_utf16().count() <= 127);
    }

    #[test]
    fn fr_6_gpu_tip_format() {
        assert_eq!(gpu_tip(Some(54)), "GPU: 54 °C");
        assert_eq!(gpu_tip(None), "GPU: –");
        assert!(gpu_tip(Some(u32::MAX)).encode_utf16().count() <= 127);
    }

    #[test]
    fn fr_4_ac2_ram_tip_format() {
        assert_eq!(ram_tip(Some(42), 63, 159), "RAM: 42 % (6,3 из 15,9 ГБ)");
        assert_eq!(
            ram_tip(Some(100), 10240, 10240),
            "RAM: 100 % (1024,0 из 1024,0 ГБ)"
        );
        assert_eq!(ram_tip(None, 0, 0), "RAM: –");
    }

    #[test]
    fn fr_4_ac2_tip_fits_sz_tip() {
        let max = tenths_of_gb(u64::MAX);
        let units = |s: String| s.encode_utf16().count();
        assert!(units(ram_tip(Some(100), max, max)) <= 127);
        assert!(units(cpu_tip(Some(100))) <= 127);
    }
}
