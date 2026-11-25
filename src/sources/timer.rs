//! Stopwatch / countdown state machine. Pure: every method takes `now`.

use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Stopwatch,
    Countdown(Duration),
}

#[derive(Clone, Copy, Debug)]
enum Run {
    Stopped,
    Running { since: Instant, acc: Duration },
    Paused { acc: Duration },
    Finished,
}

#[derive(Clone, Copy, Debug)]
pub struct Timer {
    mode: Mode,
    run: Run,
}

impl Timer {
    pub fn new(mode: Mode) -> Self {
        Self {
            mode,
            run: Run::Stopped,
        }
    }

    pub fn mode(&self) -> Mode {
        self.mode
    }

    /// Stopped/paused/finished start running; running pauses.
    pub fn toggle(&mut self, now: Instant) {
        self.run = match self.run {
            Run::Stopped | Run::Finished => Run::Running {
                since: now,
                acc: Duration::ZERO,
            },
            Run::Paused { acc } => Run::Running { since: now, acc },
            Run::Running { since, acc } => Run::Paused {
                acc: acc + now.saturating_duration_since(since),
            },
        };
    }

    pub fn reset(&mut self, _now: Instant) {
        self.run = Run::Stopped;
    }

    pub fn elapsed(&self, now: Instant) -> Duration {
        let raw = match self.run {
            Run::Stopped => Duration::ZERO,
            Run::Running { since, acc } => acc + now.saturating_duration_since(since),
            Run::Paused { acc } => acc,
            Run::Finished => return self.limit().unwrap_or(Duration::ZERO),
        };
        self.limit().map_or(raw, |d| raw.min(d))
    }

    /// `None` for the stopwatch.
    pub fn remaining(&self, now: Instant) -> Option<Duration> {
        self.limit().map(|d| d.saturating_sub(self.elapsed(now)))
    }

    pub fn is_running(&self) -> bool {
        matches!(self.run, Run::Running { .. })
    }

    pub fn is_paused(&self) -> bool {
        matches!(self.run, Run::Paused { .. })
    }

    /// True exactly once when a running countdown reaches zero.
    pub fn poll(&mut self, now: Instant) -> bool {
        if self.is_running() && self.remaining(now) == Some(Duration::ZERO) {
            self.run = Run::Finished;
            return true;
        }
        false
    }

    fn limit(&self) -> Option<Duration> {
        match self.mode {
            Mode::Stopwatch => None,
            Mode::Countdown(d) => Some(d),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(n: u64) -> Duration {
        Duration::from_secs(n)
    }

    #[test]
    fn fr_5_ac1_start_pause_start_adds_up() {
        let t0 = Instant::now();
        let mut t = Timer::new(Mode::Stopwatch);
        t.toggle(t0);
        t.toggle(t0 + s(3));
        assert!(t.is_paused());
        assert_eq!(t.elapsed(t0 + s(8)), s(3));
        t.toggle(t0 + s(10));
        assert!(t.is_running());
        assert_eq!(t.elapsed(t0 + s(12)), s(5));
    }

    #[test]
    fn fr_5_ac1_reset_zeroes() {
        let t0 = Instant::now();
        let mut t = Timer::new(Mode::Stopwatch);
        t.toggle(t0);
        t.reset(t0 + s(2));
        assert_eq!(t.elapsed(t0 + s(5)), Duration::ZERO);
        assert!(!t.is_running() && !t.is_paused());

        t.toggle(t0);
        t.toggle(t0 + s(4));
        t.reset(t0 + s(5));
        assert_eq!(t.elapsed(t0 + s(6)), Duration::ZERO);
        assert!(!t.is_paused());

        let mut c = Timer::new(Mode::Countdown(s(1)));
        c.toggle(t0);
        assert!(c.poll(t0 + s(1)));
        c.reset(t0 + s(2));
        assert_eq!(c.elapsed(t0 + s(2)), Duration::ZERO);
        assert!(!c.is_running());
    }

    #[test]
    fn fr_5_ac2_countdown_finishes_exactly_on_time() {
        let t0 = Instant::now();
        let d = s(600);
        let mut t = Timer::new(Mode::Countdown(d));
        t.toggle(t0);
        assert!(!t.poll(t0 + d - Duration::from_nanos(1)));
        assert!(t.poll(t0 + d));
        assert!(!t.poll(t0 + d));
        assert!(!t.poll(t0 + d + s(5)));
        assert_eq!(t.remaining(t0 + d + s(5)), Some(Duration::ZERO));
    }

    #[test]
    fn fr_5_ac2_paused_countdown_does_not_finish() {
        let t0 = Instant::now();
        let mut t = Timer::new(Mode::Countdown(s(10)));
        t.toggle(t0);
        t.toggle(t0 + s(4));
        assert!(!t.poll(t0 + s(1000)));
        t.toggle(t0 + s(1000));
        assert!(!t.poll(t0 + s(1005)));
        assert!(t.poll(t0 + s(1006)));
    }

    #[test]
    fn fr_5_ac2_finished_toggle_restarts() {
        let t0 = Instant::now();
        let mut t = Timer::new(Mode::Countdown(s(10)));
        t.toggle(t0);
        assert!(t.poll(t0 + s(10)));
        t.toggle(t0 + s(20));
        assert!(t.is_running());
        assert_eq!(t.remaining(t0 + s(20)), Some(s(10)));
        assert!(t.poll(t0 + s(30)));
    }

    #[test]
    fn fr_5_stopwatch_never_finishes() {
        let t0 = Instant::now();
        let mut t = Timer::new(Mode::Stopwatch);
        t.toggle(t0);
        assert!(!t.poll(t0 + s(1000 * 3600)));
        assert_eq!(t.remaining(t0 + s(1000 * 3600)), None);
    }

    #[test]
    fn fr_5_earlier_instant_does_not_panic() {
        let t0 = Instant::now() + s(10);
        let mut t = Timer::new(Mode::Stopwatch);
        t.toggle(t0);
        assert_eq!(t.elapsed(t0 - s(1)), Duration::ZERO);
        t.toggle(t0 - s(1));
        assert_eq!(t.elapsed(t0 - s(2)), Duration::ZERO);
    }
}
