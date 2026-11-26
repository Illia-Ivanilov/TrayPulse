use std::fmt;

/// The crate's single error type; grows with later tasks.
#[derive(Debug)]
pub enum Error {
    Windows(windows::core::Error),
    Nvml(nvml_wrapper::error::NvmlError),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Windows(e) => write!(f, "windows error: {e}"),
            Error::Nvml(e) => write!(f, "nvml error: {e}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<windows::core::Error> for Error {
    fn from(e: windows::core::Error) -> Self {
        Error::Windows(e)
    }
}

impl From<nvml_wrapper::error::NvmlError> for Error {
    fn from(e: nvml_wrapper::error::NvmlError) -> Self {
        Error::Nvml(e)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fr_6_nvml_error_display() {
        let s = Error::from(nvml_wrapper::error::NvmlError::DriverNotLoaded).to_string();
        assert!(s.starts_with("nvml error:"));
        assert!(s.contains("driver is not loaded"));
    }
}
