use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use windows::Win32::Foundation::SYSTEMTIME;
use windows::Win32::System::SystemInformation::GetLocalTime;

/// `%LOCALAPPDATA%\traypulse\traypulse.log`; `None` when the variable is unset.
fn default_path() -> Option<PathBuf> {
    let base = std::env::var_os("LOCALAPPDATA")?;
    Some(PathBuf::from(base).join("traypulse").join("traypulse.log"))
}

fn format_line(t: &SYSTEMTIME, level: &str, msg: &str) -> String {
    // One entry per line: line breaks in the message would forge extra entries.
    let msg = msg.replace(['\r', '\n'], " ");
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02} {level} {msg}",
        t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond
    )
}

fn format_panic(payload: &str, location: Option<(&str, u32)>) -> String {
    match location {
        Some((file, line)) => format!("panic: {payload} at {file}:{line}"),
        None => format!("panic: {payload}"),
    }
}

/// Appends one line, creating the directory; every failure is swallowed so
/// the program never fails because of the log.
fn write_line(path: &Path, line: &str) {
    if let Some(dir) = path.parent() {
        let _ = fs::create_dir_all(dir);
    }
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(f, "{line}");
    }
}

pub fn log(level: &str, msg: &str) {
    if let Some(path) = default_path() {
        // SAFETY: GetLocalTime has no preconditions.
        let now = unsafe { GetLocalTime() };
        write_line(&path, &format_line(&now, level, msg));
    }
}

pub fn install_panic_hook() {
    std::panic::set_hook(Box::new(|info| {
        let payload = info
            .payload()
            .downcast_ref::<&str>()
            .copied()
            .or_else(|| info.payload().downcast_ref::<String>().map(String::as_str))
            .unwrap_or("non-string payload");
        let loc = info.location().map(|l| (l.file(), l.line()));
        log("ERROR", &format_panic(payload, loc));
    }));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn log_format_line_has_time_level_message() {
        let t = SYSTEMTIME {
            wYear: 2026,
            wMonth: 3,
            wDay: 7,
            wHour: 4,
            wMinute: 5,
            wSecond: 9,
            ..Default::default()
        };
        assert_eq!(
            format_line(&t, "INFO", "started"),
            "2026-03-07 04:05:09 INFO started"
        );
    }

    #[test]
    fn log_format_line_replaces_line_breaks() {
        let line = format_line(&SYSTEMTIME::default(), "INFO", "a\r\nb\nc");
        assert!(line.ends_with("INFO a  b c") && !line.contains(['\r', '\n']));
    }

    #[test]
    fn log_format_panic_with_and_without_location() {
        assert_eq!(
            format_panic("boom", Some(("src/a.rs", 12))),
            "panic: boom at src/a.rs:12"
        );
        assert_eq!(format_panic("boom", None), "panic: boom");
    }

    fn temp_dir(test: &str) -> PathBuf {
        std::env::temp_dir().join(format!("traypulse-test-{}-{test}", std::process::id()))
    }

    #[test]
    fn log_appends_lines_to_file_in_temp_dir() {
        let dir = temp_dir("append");
        let path = dir.join("sub").join("traypulse.log");
        write_line(&path, "one");
        write_line(&path, "two");
        let text = fs::read_to_string(&path).expect("log file");
        assert_eq!(text, "one\ntwo\n");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn log_write_to_unwritable_path_does_not_panic() {
        // A path whose parent is an existing file cannot be created or opened.
        let dir = temp_dir("unwritable");
        let _ = fs::create_dir_all(&dir);
        let blocker = dir.join("file");
        fs::write(&blocker, "x").expect("blocker");
        write_line(&blocker.join("traypulse.log"), "line");
        let _ = fs::remove_dir_all(&dir);
    }
}
