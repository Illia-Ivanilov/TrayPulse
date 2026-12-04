use std::fmt;

/// The crate's single error type; grows with later tasks.
#[derive(Debug)]
pub enum Error {
    Windows(windows::core::Error),
    /// GPU source problem that is not an OS status.
    Gpu(&'static str),
    /// Mouse dongle problem that is not an OS status.
    Mouse(&'static str),
    /// Settings file read/write problem.
    Io(std::io::Error),
    /// Settings problem that is not an I/O status.
    Config(&'static str),
    /// Pixel-grid art file problem at a 1-based line (0 = not tied to a line).
    Grid {
        line: usize,
        reason: &'static str,
    },
    /// A tray icon cannot be drawn; the text is the Russian reason from `text.rs`.
    Icon(&'static str),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Windows(e) => write!(f, "windows error: {e}"),
            Error::Gpu(e) => write!(f, "gpu error: {e}"),
            Error::Mouse(e) => write!(f, "mouse error: {e}"),
            Error::Io(e) => write!(f, "io error: {e}"),
            Error::Config(e) => write!(f, "config error: {e}"),
            Error::Grid { line, reason } => write!(f, "grid error at line {line}: {reason}"),
            Error::Icon(e) => write!(f, "icon error: {e}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<windows::core::Error> for Error {
    fn from(e: windows::core::Error) -> Self {
        Error::Windows(e)
    }
}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Error::Io(e)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fr_6_gpu_error_display() {
        assert_eq!(Error::Gpu("x").to_string(), "gpu error: x");
    }

    #[test]
    fn fr_7_mouse_error_display() {
        assert_eq!(Error::Mouse("x").to_string(), "mouse error: x");
    }

    #[test]
    fn fr_8_io_and_config_error_display() {
        assert_eq!(Error::Config("x").to_string(), "config error: x");
        let e: Error = std::io::Error::other("boom").into();
        assert_eq!(e.to_string(), "io error: boom");
    }
}
