//! User-facing texts (Russian, see docs/decisions.md). No literals in logic code.

/// Tray tooltip of the static icon.
pub const TRAY_TIP: &str = "taskmon";

/// Context menu item that quits the app.
pub const MENU_EXIT: &str = "Выход";

// Used by the tick from S4-T4.
#[cfg_attr(not(test), allow(dead_code))]
/// Tooltip of the CPU icon; `None` means no value yet.
pub fn cpu_tip(v: Option<u32>) -> String {
    match v {
        Some(p) => format!("CPU: {p} %"),
        None => format!("CPU: {}", crate::render::NO_VALUE),
    }
}

#[cfg_attr(not(test), allow(dead_code))]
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sources::mem::tenths_of_gb;

    #[test]
    fn fr_3_cpu_tip_format() {
        assert_eq!(cpu_tip(Some(7)), "CPU: 7 %");
        assert_eq!(cpu_tip(None), "CPU: –");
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
