//! GPU temperature from D3DKMT adapter perf data (FR-6): no vendor DLL, no admin rights.

use crate::error::Error;
use std::time::{Duration, Instant};
use windows::Wdk::Graphics::Direct3D::{
    D3DKMT_ADAPTER_PERFDATA, D3DKMT_ADAPTERINFO, D3DKMT_CLOSEADAPTER, D3DKMT_ENUMADAPTERS2,
    D3DKMT_QUERYADAPTERINFO, D3DKMTCloseAdapter, D3DKMTEnumAdapters2, D3DKMTQueryAdapterInfo,
    KMTQAITYPE_ADAPTERPERFDATA,
};

/// The only seam between the polling logic and the OS.
pub trait GpuTemp {
    /// GPU temperature in whole °C.
    fn read(&mut self) -> Result<u32, Error>;
    /// Closes the adapter and looks for one again.
    fn reinit(&mut self) -> Result<(), Error>;
}

/// `Temperature` is in tenths of °C; rounded to the nearest whole degree.
fn tenths_to_c(t: u32) -> u32 {
    t.saturating_add(5) / 10
}

fn close(h: u32) {
    // SAFETY: `h` is an adapter handle we got from D3DKMTEnumAdapters2. It is closed exactly once:
    // `D3dkmtTemp::close(&mut self)` takes the handle out of the Option before calling this, and
    // adapters we do not keep are closed right after enumeration.
    let _ = unsafe { D3DKMTCloseAdapter(&D3DKMT_CLOSEADAPTER { hAdapter: h }) };
}

/// Raw temperature (tenths of °C) of an adapter; error status for adapters without perf data.
fn query_temp(h: u32) -> Result<u32, Error> {
    let mut pd = D3DKMT_ADAPTER_PERFDATA::default();
    let mut q = D3DKMT_QUERYADAPTERINFO {
        hAdapter: h,
        Type: KMTQAITYPE_ADAPTERPERFDATA,
        pPrivateDriverData: (&raw mut pd).cast(),
        PrivateDriverDataSize: size_of::<D3DKMT_ADAPTER_PERFDATA>() as u32,
    };
    // SAFETY: `q` points to `pd`, whose size is passed; both outlive the call.
    unsafe { D3DKMTQueryAdapterInfo(&mut q) }.ok()?;
    Ok(pd.Temperature)
}

/// Keeps one open adapter handle (the one that reported a temperature); closes it on drop.
pub struct D3dkmtTemp(Option<u32>);

impl D3dkmtTemp {
    /// Called once at start (FR-6 AC1); an error means the source stays disabled.
    pub fn open() -> Result<D3dkmtTemp, Error> {
        let mut t = D3dkmtTemp(None);
        t.init()?;
        Ok(t)
    }

    fn init(&mut self) -> Result<(), Error> {
        let mut infos = [D3DKMT_ADAPTERINFO::default(); 16];
        let mut e = D3DKMT_ENUMADAPTERS2 {
            NumAdapters: infos.len() as u32,
            pAdapters: infos.as_mut_ptr(),
        };
        // SAFETY: `pAdapters` points to room for `NumAdapters` entries; the count is updated.
        unsafe { D3DKMTEnumAdapters2(&mut e) }.ok()?;
        for a in &infos[..(e.NumAdapters as usize).min(infos.len())] {
            // ponytail: the first adapter with a temperature may be the iGPU on a dual-GPU
            // laptop; GPU selection comes with settings at stage 10.
            if self.0.is_none() && query_temp(a.hAdapter).is_ok_and(|t| t > 0) {
                self.0 = Some(a.hAdapter);
            } else {
                close(a.hAdapter);
            }
        }
        self.0
            .map(|_| ())
            .ok_or(Error::Gpu("no adapter reports a temperature"))
    }

    fn close(&mut self) {
        if let Some(h) = self.0.take() {
            close(h);
        }
    }
}

impl GpuTemp for D3dkmtTemp {
    fn read(&mut self) -> Result<u32, Error> {
        let h = self.0.ok_or(Error::Gpu("adapter closed"))?;
        match query_temp(h) {
            Ok(t) if t > 0 => Ok(tenths_to_c(t)),
            r => {
                self.close();
                Err(r.err().unwrap_or(Error::Gpu("zero temperature")))
            }
        }
    }

    fn reinit(&mut self) -> Result<(), Error> {
        self.close();
        self.init()
    }
}

impl Drop for D3dkmtTemp {
    fn drop(&mut self) {
        self.close();
    }
}

/// Re-init pacing (the read period comes from the config).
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
            self.temp.get().ok_or(Error::Gpu("fake"))
        }
        fn reinit(&mut self) -> Result<(), Error> {
            self.reinits.set(self.reinits.get() + 1);
            if self.reinit_ok.get() {
                Ok(())
            } else {
                Err(Error::Gpu("fake"))
            }
        }
    }

    fn gpu(temp: Option<u32>) -> (Gpu, Fake) {
        let f = Fake::default();
        f.temp.set(temp);
        f.reinit_ok.set(true);
        (
            Gpu::new(
                Box::new(f.clone()),
                crate::config::Config::default().gpu_interval(),
                GPU_RETRY,
            ),
            f,
        )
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
        assert!(matches!(D3dkmtTemp(None).read(), Err(Error::Gpu(_))));
    }

    #[test]
    fn fr_6_ac2_temperature_rounds_to_whole_degrees() {
        assert_eq!(tenths_to_c(500), 50);
        assert_eq!(tenths_to_c(504), 50);
        assert_eq!(tenths_to_c(505), 51);
        assert_eq!(tenths_to_c(u32::MAX), u32::MAX / 10);
    }

    /// Guards only against NT-handle leaks from enumeration/re-init. Mutation check showed
    /// GetProcessHandleCount does NOT see D3DKMT adapter handles, so a missing
    /// D3DKMTCloseAdapter is not caught here (see check-by-hand list in the task file).
    #[test]
    fn fr_6_no_nt_handle_leak_after_1000_reinit_cycles() {
        use windows::Win32::System::Threading::{GetCurrentProcess, GetProcessHandleCount};
        let count = || {
            let mut n = 0;
            // SAFETY: valid pseudo handle and out pointer.
            unsafe { GetProcessHandleCount(GetCurrentProcess(), &mut n) }.expect("handle count");
            n
        };
        let mut t = D3dkmtTemp(None);
        let _ = t.reinit();
        let before = count();
        for _ in 0..1000 {
            let _ = t.reinit();
        }
        // Slack for handles of other test threads; a leak would add ~1000.
        assert!(count() <= before + 200, "{} -> {}", before, count());
    }
}
