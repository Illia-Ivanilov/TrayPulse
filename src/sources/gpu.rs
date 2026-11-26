//! NVIDIA GPU temperature through NVML (FR-6). `nvml.dll` is loaded at runtime by full path only.
#![allow(dead_code)] // until S6-T3 wires it

use crate::error::Error;
use nvml_wrapper::Nvml;
use nvml_wrapper::enum_wrappers::device::TemperatureSensor;
use nvml_wrapper::error::NvmlError;
use std::ffi::OsString;
use std::path::PathBuf;
use windows::Win32::System::SystemInformation::GetSystemDirectoryW;

/// The only seam between the polling logic and NVML.
pub trait GpuTemp {
    /// Temperature of GPU 0 in °C.
    fn read(&mut self) -> Result<u32, Error>;
    /// Drops the NVML session and opens a new one.
    fn reinit(&mut self) -> Result<(), Error>;
}

/// Stores only `Nvml`, never a `Device` (FR-6 AC2): the device is looked up on every read.
pub struct NvmlTemp(Option<Nvml>);

/// Candidate locations of `nvml.dll`, most trusted first. Never the bare name (DLL hijacking).
fn nvml_paths() -> Vec<PathBuf> {
    let mut paths = Vec::new();
    let mut buf = [0u16; 260];
    // SAFETY: `buf` is a valid writable buffer; the call returns the length written (0 on error).
    let n = unsafe { GetSystemDirectoryW(Some(&mut buf)) } as usize;
    if n > 0 && n < buf.len() {
        paths.push(
            PathBuf::from(OsString::from(String::from_utf16_lossy(&buf[..n]))).join("nvml.dll"),
        );
    }
    if let Some(pf) = std::env::var_os("ProgramFiles") {
        paths.push(PathBuf::from(pf).join(r"NVIDIA Corporation\NVSMI\nvml.dll"));
    }
    paths
}

fn init_nvml() -> Result<Nvml, Error> {
    let mut last = NvmlError::DriverNotLoaded;
    for path in nvml_paths() {
        match Nvml::builder().lib_path(path.as_os_str()).init() {
            Ok(nvml) => return Ok(nvml),
            Err(e) => last = e,
        }
    }
    Err(last.into())
}

impl NvmlTemp {
    /// Called once at start (FR-6 AC1); an error means the source stays disabled.
    pub fn open() -> Result<NvmlTemp, Error> {
        Ok(NvmlTemp(Some(init_nvml()?)))
    }
}

impl GpuTemp for NvmlTemp {
    fn read(&mut self) -> Result<u32, Error> {
        let nvml = self.0.as_ref().ok_or(NvmlError::Uninitialized)?;
        Ok(nvml
            .device_by_index(0)?
            .temperature(TemperatureSensor::Gpu)?)
    }

    fn reinit(&mut self) -> Result<(), Error> {
        // Drop first (nvmlShutdown); on failure the field stays None.
        self.0 = None;
        self.0 = Some(init_nvml()?);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fr_6_ac2_closed_wrapper_reads_error() {
        assert!(matches!(
            NvmlTemp(None).read(),
            Err(Error::Nvml(NvmlError::Uninitialized))
        ));
    }
}
