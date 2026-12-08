//! Autostart through the per-user `Run` registry key (FR-8 AC4).

use crate::error::Error;
use crate::log;
use std::path::Path;
use windows_registry::CURRENT_USER;

pub const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
pub const RUN_VALUE: &str = "traypulse";

/// HRESULT_FROM_WIN32(ERROR_FILE_NOT_FOUND).
const NOT_FOUND: i32 = 0x8007_0002_u32 as i32;

/// The one `Run` value; a seam so tests never touch the real registry.
pub trait RunKey {
    fn get(&self) -> Result<Option<String>, Error>;
    fn set(&self, value: &str) -> Result<(), Error>;
    fn remove(&self) -> Result<(), Error>;
}

pub struct HkcuRun;

fn missing_ok<T>(r: windows_registry::Result<T>, none: T) -> Result<T, Error> {
    match r {
        Err(e) if e.code().0 == NOT_FOUND => Ok(none),
        other => Ok(other?),
    }
}

impl RunKey for HkcuRun {
    fn get(&self) -> Result<Option<String>, Error> {
        let read = || CURRENT_USER.open(RUN_KEY)?.get_string(RUN_VALUE).map(Some);
        missing_ok(read(), None)
    }

    fn set(&self, value: &str) -> Result<(), Error> {
        Ok(CURRENT_USER.create(RUN_KEY)?.set_string(RUN_VALUE, value)?)
    }

    fn remove(&self) -> Result<(), Error> {
        let rm = || {
            CURRENT_USER
                .options()
                .write()
                .open(RUN_KEY)?
                .remove_value(RUN_VALUE)
        };
        missing_ok(rm(), ())
    }
}

/// The command stored in the `Run` value: the quoted exe path.
pub fn run_value(exe: &Path) -> Result<String, Error> {
    let exe = exe
        .to_str()
        .ok_or(Error::Config("exe path is not valid UTF-8"))?;
    Ok(format!("\"{exe}\""))
}

/// True when `value`, unquoted, equals `exe` case-insensitively (Q4).
pub fn points_to(value: &str, exe: &str) -> bool {
    let v = value.trim();
    let v = v
        .strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .unwrap_or(v);
    !v.is_empty() && v.to_lowercase() == exe.to_lowercase()
}

pub fn is_enabled(key: &dyn RunKey, exe: &str) -> Result<bool, Error> {
    Ok(key.get()?.is_some_and(|v| points_to(&v, exe)))
}

pub fn set_enabled(key: &dyn RunKey, exe: &str, on: bool) -> Result<(), Error> {
    if on {
        key.set(&run_value(Path::new(exe))?)
    } else {
        key.remove()
    }
}

/// Flips the real state (re-read, not a menu snapshot); returns the new state.
pub fn toggle(key: &dyn RunKey, exe: &str) -> Result<bool, Error> {
    let on = !is_enabled(key, exe)?;
    set_enabled(key, exe, on)?;
    Ok(on)
}

fn exe_path() -> Result<String, Error> {
    let exe = std::env::current_exe()?;
    run_value(&exe)?; // rejects a non-UTF-8 path
    Ok(exe.to_string_lossy().into_owned())
}

/// Checkbox state for the menu: the real registry; an error is logged and shows unchecked.
pub fn menu_checked() -> bool {
    exe_path()
        .and_then(|e| is_enabled(&HkcuRun, &e))
        .unwrap_or_else(|e| {
            log::log("ERROR", &format!("autostart: {e}"));
            false
        })
}

/// Menu command: toggles the real `Run` value; an error is only logged.
pub fn toggle_from_menu() {
    if let Err(e) = exe_path().and_then(|e| toggle(&HkcuRun, &e)) {
        log::log("ERROR", &format!("autostart: {e}"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    const EXE: &str = r"C:\Program Files\tp\traypulse.exe";

    fn rv(exe: &str) -> String {
        run_value(Path::new(exe)).expect("utf8")
    }

    #[test]
    fn fr_14_ac1_iss_run_value_matches_autostart() {
        let iss = include_str!("../installer/traypulse.iss");
        assert!(iss.contains(RUN_KEY));
        assert!(iss.contains(&format!("ValueName: \"{RUN_VALUE}\"")));
        // same format as `run_value`: the quoted exe path
        let data = rv(r"{app}\traypulse.exe").replace('"', "\"\"");
        assert!(iss.contains(&format!("ValueData: \"{data}\"")), "{data}");
    }

    #[derive(Default)]
    struct Fake(RefCell<Option<String>>);

    impl RunKey for Fake {
        fn get(&self) -> Result<Option<String>, Error> {
            Ok(self.0.borrow().clone())
        }
        fn set(&self, v: &str) -> Result<(), Error> {
            *self.0.borrow_mut() = Some(v.to_string());
            Ok(())
        }
        fn remove(&self) -> Result<(), Error> {
            *self.0.borrow_mut() = None;
            Ok(())
        }
    }

    struct Failing;

    impl RunKey for Failing {
        fn get(&self) -> Result<Option<String>, Error> {
            Err(Error::Config("registry"))
        }
        fn set(&self, _: &str) -> Result<(), Error> {
            Err(Error::Config("registry"))
        }
        fn remove(&self) -> Result<(), Error> {
            Err(Error::Config("registry"))
        }
    }

    #[test]
    fn fr_8_ac4_run_value_is_quoted() {
        assert_eq!(rv(EXE), format!("\"{EXE}\""));
    }

    #[test]
    fn fr_8_ac4_points_to() {
        assert!(points_to(&rv(EXE), EXE));
        assert!(points_to(&rv(EXE).to_uppercase(), EXE));
        assert!(points_to(EXE, EXE));
        assert!(!points_to(r"C:\other\traypulse.exe", EXE));
        assert!(!points_to("", EXE));
    }

    #[test]
    fn fr_8_ac4_points_to_cyrillic_case() {
        assert!(points_to(
            r#""C:\Users\ИВАН\traypulse.exe""#,
            r"C:\Users\иван\traypulse.exe"
        ));
    }

    #[cfg(windows)]
    #[test]
    fn fr_8_ac4_run_value_rejects_non_utf8() {
        use std::os::windows::ffi::OsStringExt;
        let bad = std::ffi::OsString::from_wide(&[0x43, 0xD800]);
        assert!(run_value(Path::new(&bad)).is_err());
    }

    #[test]
    fn fr_8_ac4_enable_disable_round_trip() {
        let f = Fake::default();
        assert!(!is_enabled(&f, EXE).expect("ok"));
        set_enabled(&f, EXE, true).expect("ok");
        assert_eq!(f.get().expect("ok"), Some(rv(EXE)));
        assert!(is_enabled(&f, EXE).expect("ok"));
        set_enabled(&f, EXE, false).expect("ok");
        assert_eq!(f.get().expect("ok"), None);
    }

    #[test]
    fn fr_8_ac4_stale_path_shows_disabled_and_is_overwritten() {
        let f = Fake::default();
        f.set(&rv(r"C:\old\traypulse.exe")).expect("ok");
        assert!(!is_enabled(&f, EXE).expect("ok"));
        set_enabled(&f, EXE, true).expect("ok");
        assert_eq!(f.get().expect("ok"), Some(rv(EXE)));
    }

    #[test]
    fn fr_8_ac4_toggle_reads_registry_not_snapshot() {
        let f = Fake::default();
        assert!(!is_enabled(&f, EXE).expect("ok")); // menu snapshot: unchecked
        f.set(&rv(EXE)).expect("ok"); // changed after the menu opened
        assert!(!toggle(&f, EXE).expect("ok"));
        assert_eq!(f.get().expect("ok"), None);
        assert!(toggle(&f, EXE).expect("ok"));
        assert_eq!(f.get().expect("ok"), Some(rv(EXE)));
        assert!(toggle(&Failing, EXE).is_err());
    }

    #[test]
    fn fr_8_ac4_registry_error_is_err_not_panic() {
        assert!(is_enabled(&Failing, EXE).is_err());
        assert!(set_enabled(&Failing, EXE, true).is_err());
        assert!(set_enabled(&Failing, EXE, false).is_err());
    }
}
