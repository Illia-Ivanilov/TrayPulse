#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod error;
mod log;

use error::Error;
use windows::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE};
use windows::Win32::System::Threading::CreateMutexW;
use windows::core::PCWSTR;

const SINGLE_INSTANCE_NAME: &str = r"Local\taskmon-single-instance";

/// Holds the named mutex; released on drop.
struct SingleInstance(HANDLE);

impl SingleInstance {
    /// `Ok(None)` means another holder of `name` already exists.
    fn acquire(name: &str) -> Result<Option<SingleInstance>, Error> {
        let wide: Vec<u16> = name.encode_utf16().chain(Some(0)).collect();
        // SAFETY: `wide` is a NUL-terminated UTF-16 string that outlives the call.
        let handle = unsafe { CreateMutexW(None, false, PCWSTR(wide.as_ptr()))? };
        // SAFETY: read right after CreateMutexW, before any other Win32 call on this thread.
        let exists = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
        let guard = SingleInstance(handle);
        // On `exists` the guard drops here and closes our duplicate handle.
        Ok(if exists { None } else { Some(guard) })
    }
}

impl Drop for SingleInstance {
    fn drop(&mut self) {
        // SAFETY: the handle was returned by CreateMutexW and is closed exactly once.
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

fn run() -> Result<(), Error> {
    let Some(_guard) = SingleInstance::acquire(SINGLE_INSTANCE_NAME)? else {
        return Ok(());
    };
    Ok(())
}

fn main() {
    log::install_panic_hook();
    log::log("INFO", "start");
    if let Err(e) = run() {
        log::log("ERROR", &e.to_string());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn name(test: &str) -> String {
        format!(r"Local\taskmon-test-{}-{test}", std::process::id())
    }

    #[test]
    fn fr_1_1_second_acquire_reports_existing() {
        let n = name("second");
        let first = SingleInstance::acquire(&n).expect("acquire");
        assert!(first.is_some());
        assert!(SingleInstance::acquire(&n).expect("acquire").is_none());
    }

    #[test]
    fn fr_1_1_mutex_name_has_backslash_and_no_tab() {
        assert!(SINGLE_INSTANCE_NAME.contains('\\') && !SINGLE_INSTANCE_NAME.contains('\t'));
    }

    #[test]
    fn fr_1_1_mutex_released_on_drop() {
        let n = name("drop");
        drop(SingleInstance::acquire(&n).expect("acquire"));
        assert!(SingleInstance::acquire(&n).expect("acquire").is_some());
    }
}
