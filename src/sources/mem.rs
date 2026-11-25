//! Physical memory from `GlobalMemoryStatusEx` (FR-4).
#![cfg_attr(not(test), allow(dead_code))] // wired by the tick in S4-T4

use crate::error::Error;
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};

/// Bytes, load in percent.
#[derive(Clone, Copy, Debug)]
pub struct Memory {
    pub load: u32,
    pub total: u64,
    pub avail: u64,
}

impl Memory {
    pub fn used(&self) -> u64 {
        self.total.saturating_sub(self.avail)
    }
}

pub fn read() -> Result<Memory, Error> {
    let mut s = MEMORYSTATUSEX {
        dwLength: size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    // SAFETY: `s` is valid for writes and `dwLength` is set as the API requires.
    unsafe { GlobalMemoryStatusEx(&mut s)? };
    Ok(Memory {
        load: s.dwMemoryLoad.min(100),
        total: s.ullTotalPhys,
        avail: s.ullAvailPhys,
    })
}

/// GB (2^30 bytes, like Task Manager) as a count of tenths, rounded half up.
pub fn tenths_of_gb(bytes: u64) -> u64 {
    // u128: `bytes * 10` overflows u64 near the top of the range.
    ((u128::from(bytes) * 10 + (1 << 29)) >> 30) as u64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fr_4_ac2_tenths_of_gb() {
        assert_eq!(tenths_of_gb(0), 0);
        assert_eq!(tenths_of_gb(1 << 30), 10);
        assert_eq!(tenths_of_gb(1_116_691_497), 10); // 1.04 GiB
        assert_eq!(tenths_of_gb(1_127_428_915), 10); // just below 1.05 GiB
        assert_eq!(tenths_of_gb(1_127_428_916), 11); // 1.05 GiB
        assert_eq!(tenths_of_gb(17_114_991_944), 159); // 15.94 GiB
        assert_eq!(tenths_of_gb(1 << 40), 10240);
    }

    #[test]
    fn fr_4_ac1_read_does_not_panic() {
        let m = read().expect("GlobalMemoryStatusEx works on every Windows");
        assert!(m.load <= 100);
        assert!(0 < m.avail && m.avail <= m.total);
        assert_eq!(m.used(), m.total - m.avail);
    }
}
