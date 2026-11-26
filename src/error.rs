use std::fmt;

/// The crate's single error type; grows with later tasks.
#[derive(Debug)]
pub enum Error {
    Windows(windows::core::Error),
    /// GPU source problem that is not an OS status.
    Gpu(&'static str),
    /// Mouse dongle problem that is not an OS status.
    #[cfg_attr(not(test), allow(dead_code))] // until S7-T7
    Mouse(&'static str),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Windows(e) => write!(f, "windows error: {e}"),
            Error::Gpu(e) => write!(f, "gpu error: {e}"),
            Error::Mouse(e) => write!(f, "mouse error: {e}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<windows::core::Error> for Error {
    fn from(e: windows::core::Error) -> Self {
        Error::Windows(e)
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
}
