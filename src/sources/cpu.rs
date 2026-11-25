//! CPU load from `GetSystemTimes` deltas (FR-3).
#![cfg_attr(not(test), allow(dead_code))] // wired by the tick in S4-T4

use crate::error::Error;
use windows::Win32::Foundation::FILETIME;
use windows::Win32::System::Threading::GetSystemTimes;

/// Cumulative system times in 100 ns units; `kernel` already includes `idle`.
#[derive(Clone, Copy, Debug)]
pub struct Times {
    pub idle: u64,
    pub kernel: u64,
    pub user: u64,
}

/// Load 0.0..=1.0 between two samples; `None` when it cannot be computed.
pub fn usage(prev: Option<Times>, cur: Times) -> Option<f32> {
    let prev = prev?;
    let idle = cur.idle.checked_sub(prev.idle)?;
    let kernel = cur.kernel.checked_sub(prev.kernel)?;
    let user = cur.user.checked_sub(prev.user)?;
    let total = kernel.checked_add(user)?;
    if total == 0 {
        return None;
    }
    let busy = total.saturating_sub(idle);
    Some((busy as f64 / total as f64).clamp(0.0, 1.0) as f32)
}

/// Whole percent 0..=100.
pub fn percent(f: f32) -> u32 {
    (f * 100.0).round().clamp(0.0, 100.0) as u32
}

fn to_u64(t: FILETIME) -> u64 {
    (u64::from(t.dwHighDateTime) << 32) | u64::from(t.dwLowDateTime)
}

pub fn read() -> Result<Times, Error> {
    let (mut idle, mut kernel, mut user) = (
        FILETIME::default(),
        FILETIME::default(),
        FILETIME::default(),
    );
    // SAFETY: the three pointers are valid for the duration of the call.
    unsafe { GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user))? };
    Ok(Times {
        idle: to_u64(idle),
        kernel: to_u64(kernel),
        user: to_u64(user),
    })
}

#[derive(Default)]
pub struct Cpu {
    prev: Option<Times>,
}

impl Cpu {
    /// Stores `cur` and returns the load since the previous sample.
    pub fn sample(&mut self, cur: Times) -> Option<u32> {
        let r = usage(self.prev, cur).map(percent);
        self.prev = Some(cur);
        r
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(idle: u64, kernel: u64, user: u64) -> Times {
        Times { idle, kernel, user }
    }

    #[test]
    fn fr_3_ac1_usage_0_50_100() {
        let z = t(0, 0, 0);
        assert_eq!(usage(Some(z), t(100, 100, 0)), Some(0.0));
        assert_eq!(usage(Some(z), t(50, 100, 0)), Some(0.5));
        assert_eq!(usage(Some(z), t(0, 100, 0)), Some(1.0));
        assert_eq!(usage(Some(z), t(50, 60, 40)), Some(0.5));
    }

    #[test]
    fn fr_3_ac1_zero_delta_is_none() {
        let a = t(10, 20, 30);
        assert_eq!(usage(Some(a), a), None);
    }

    #[test]
    fn fr_3_ac1_first_sample_is_none() {
        assert_eq!(usage(None, t(1, 2, 3)), None);
        let mut c = Cpu::default();
        assert_eq!(c.sample(t(0, 0, 0)), None);
        assert_eq!(c.sample(t(50, 100, 0)), Some(50));
    }

    #[test]
    fn fr_3_ac1_counter_going_back_is_none() {
        assert_eq!(usage(Some(t(10, 20, 30)), t(5, 20, 30)), None);
        assert_eq!(usage(Some(t(10, 20, 30)), t(10, 10, 30)), None);
        assert_eq!(usage(Some(t(10, 20, 30)), t(10, 20, 10)), None);
    }

    #[test]
    fn fr_3_ac1_sample_recovers_after_counter_going_back() {
        let mut c = Cpu::default();
        assert_eq!(c.sample(t(100, 200, 100)), None);
        assert_eq!(c.sample(t(50, 100, 50)), None); // went back
        assert_eq!(c.sample(t(100, 200, 100)), Some(67)); // delta from the reset point: (150 - 50) / 150
    }

    #[test]
    fn fr_3_percent_rounds_and_clamps() {
        assert_eq!(percent(0.0), 0);
        assert_eq!(percent(0.424), 42);
        assert_eq!(percent(0.996), 100);
        assert_eq!(percent(1.2), 100);
        assert_eq!(percent(-0.1), 0);
    }

    #[test]
    fn fr_3_read_does_not_panic() {
        let r = read().expect("GetSystemTimes works on every Windows");
        assert!(r.kernel >= r.idle);
    }
}
