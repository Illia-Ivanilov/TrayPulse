//! NVIDIA GPU temperature through NVML (FR-6). `nvml.dll` is loaded at runtime by full path only.
#![allow(dead_code)] // until S6-T3 wires it

use crate::error::Error;
use nvml_wrapper::Nvml;
use nvml_wrapper::enum_wrappers::device::TemperatureSensor;
use nvml_wrapper::error::NvmlError;
use std::ffi::OsString;
use std::path::PathBuf;
use std::time::{Duration, Instant};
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

/// Read period and re-init pacing; constants until the config at stage 8.
pub const GPU_INTERVAL: Duration = Duration::from_secs(2);
pub const GPU_RETRY: Duration = Duration::from_secs(60);

/// Polling logic on top of a `GpuTemp`: paced reads, «–» on error, paced re-init.
pub struct Gpu {
    src: Box<dyn GpuTemp>,
    interval: Duration,
    retry: Duration,
    next_read: Option<Instant>,
    last_reinit: Option<Instant>,
    failed: bool,
}

impl Gpu {
    pub fn new(src: Box<dyn GpuTemp>, interval: Duration, retry: Duration) -> Gpu {
        Gpu {
            src,
            interval,
            retry,
            next_read: None,
            last_reinit: None,
            failed: false,
        }
    }

    /// `None`: not due, nothing to show. `Some(None)`: read failed (show «–»).
    /// `log_error` is called only when reads start failing.
    pub fn poll(&mut self, now: Instant, mut log_error: impl FnMut(&Error)) -> Option<Option<u32>> {
        if self.next_read.is_some_and(|n| now < n) {
            return None;
        }
        self.next_read = now.checked_add(self.interval);
        match self.src.read() {
            Ok(t) => {
                self.failed = false;
                Some(Some(t))
            }
            Err(e) => {
                if !self.failed {
                    self.failed = true;
                    log_error(&e);
                }
                let due = self.last_reinit.is_none_or(|l| {
                    now.checked_duration_since(l)
                        .is_some_and(|d| d >= self.retry)
                });
                if due {
                    self.last_reinit = Some(now);
                    let _ = self.src.reinit(); // a failed re-init is retried after `retry`
                }
                Some(None)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::rc::Rc;

    /// Fake source: `temp` is the next read result (`None` = error), counters are shared.
    #[derive(Clone, Default)]
    struct Fake {
        temp: Rc<Cell<Option<u32>>>,
        reads: Rc<Cell<u32>>,
        reinits: Rc<Cell<u32>>,
        reinit_ok: Rc<Cell<bool>>,
    }

    impl GpuTemp for Fake {
        fn read(&mut self) -> Result<u32, Error> {
            self.reads.set(self.reads.get() + 1);
            self.temp.get().ok_or(NvmlError::Uninitialized.into())
        }
        fn reinit(&mut self) -> Result<(), Error> {
            self.reinits.set(self.reinits.get() + 1);
            if self.reinit_ok.get() {
                Ok(())
            } else {
                Err(NvmlError::DriverNotLoaded.into())
            }
        }
    }

    fn gpu(temp: Option<u32>) -> (Gpu, Fake) {
        let f = Fake::default();
        f.temp.set(temp);
        f.reinit_ok.set(true);
        (Gpu::new(Box::new(f.clone()), GPU_INTERVAL, GPU_RETRY), f)
    }

    fn s(n: u64) -> Duration {
        Duration::from_secs(n)
    }

    #[test]
    fn fr_6_ac2_reads_every_two_seconds() {
        let (mut g, f) = gpu(Some(54));
        let t0 = Instant::now();
        for i in 0..=10 {
            let r = g.poll(t0 + s(i), |_| {});
            assert_eq!(
                r,
                if i % 2 == 0 { Some(Some(54)) } else { None },
                "tick {i}"
            );
        }
        assert_eq!(f.reads.get(), 6);
    }

    #[test]
    fn fr_6_ac4_normal_read() {
        let (mut g, f) = gpu(Some(54));
        let mut logged = 0;
        assert_eq!(g.poll(Instant::now(), |_| logged += 1), Some(Some(54)));
        assert_eq!((f.reinits.get(), logged), (0, 0));
    }

    #[test]
    fn fr_6_ac3_read_error_shows_dash() {
        let (mut g, f) = gpu(None);
        let t0 = Instant::now();
        let mut logged = 0;
        for i in 0..3 {
            assert_eq!(g.poll(t0 + s(i * 2), |_| logged += 1), Some(None));
        }
        assert_eq!(logged, 1);
        f.temp.set(Some(50));
        assert_eq!(g.poll(t0 + s(6), |_| logged += 1), Some(Some(50)));
        f.temp.set(None);
        assert_eq!(g.poll(t0 + s(8), |_| logged += 1), Some(None));
        assert_eq!(logged, 2);
    }

    #[test]
    fn fr_6_ac3_reinit_at_most_once_per_minute() {
        let (mut g, f) = gpu(None);
        let t0 = Instant::now();
        for i in 0..=90 {
            g.poll(t0 + s(i * 2), |_| {});
        }
        assert_eq!(f.reinits.get(), 4); // 0, 60, 120, 180 s

        let (mut g, f) = gpu(None);
        for i in 0..=90 {
            if i == 15 {
                f.temp.set(Some(50));
            }
            g.poll(t0 + s(i * 2), |_| {});
        }
        assert_eq!(f.reinits.get(), 1);
    }

    #[test]
    fn fr_6_ac3_failed_reinit_keeps_trying() {
        let (mut g, f) = gpu(None);
        f.reinit_ok.set(false);
        let t0 = Instant::now();
        for i in 0..=90 {
            assert_eq!(g.poll(t0 + s(i * 2), |_| {}), Some(None));
        }
        assert_eq!(f.reinits.get(), 4);
    }

    #[test]
    fn fr_6_earlier_instant_does_not_panic() {
        let (mut g, _) = gpu(None);
        let t0 = Instant::now() + s(10);
        g.poll(t0, |_| {});
        assert_eq!(g.poll(t0 - s(1), |_| {}), None);
    }

    #[test]
    fn fr_6_ac2_closed_wrapper_reads_error() {
        assert!(matches!(
            NvmlTemp(None).read(),
            Err(Error::Nvml(NvmlError::Uninitialized))
        ));
    }
}
