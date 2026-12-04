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

/// Largest number drawn on the icon (three glyphs).
const ICON_MAX: u64 = 999;

fn whole_secs(d: Duration, round_up: bool) -> u64 {
    d.as_secs() + u64::from(round_up && d.subsec_nanos() > 0)
}

/// Number drawn on the icon: seconds in the last minute (countdown) or the
/// first minute (stopwatch), whole minutes otherwise.
pub fn icon_value(t: &Timer, now: Instant) -> u32 {
    let v = match t.remaining(now) {
        Some(r) => {
            let s = whole_secs(r, true);
            if s <= 60 { s } else { s.div_ceil(60) }
        }
        None => {
            let s = whole_secs(t.elapsed(now), false);
            if s < 60 { s } else { s / 60 }
        }
    };
    v.min(ICON_MAX) as u32
}

/// Ring fill of the shape icon, 0..=100. Countdown: share left, rounded up (0 only when nothing
/// is left; a zero-length countdown is 0). Stopwatch: share of the current `ring` turn, rounded
/// down, wraps to 0 every `ring` (0 for a zero `ring`).
pub fn ring_level(t: &Timer, now: Instant, ring: Duration) -> u8 {
    let (num, den) = match (t.remaining(now), t.mode()) {
        (Some(left), Mode::Countdown(total)) => (left.as_nanos() * 100, total.as_nanos()),
        _ => (
            t.elapsed(now).as_nanos() % ring.as_nanos().max(1) * 100,
            ring.as_nanos(),
        ),
    };
    if den == 0 {
        return 0;
    }
    let round_up = matches!(t.mode(), Mode::Countdown(_));
    u8::try_from(if round_up {
        num.div_ceil(den)
    } else {
        num / den
    })
    .unwrap_or(100)
}

/// `m:ss`, minutes not padded and not wrapped at 60.
pub fn clock(d: Duration, round_up: bool) -> String {
    let s = whole_secs(d, round_up);
    format!("{}:{:02}", s / 60, s % 60)
}

/// Milliseconds until a running countdown ends, rounded up and at least 1; `None` otherwise.
pub fn end_delay_ms(t: &Timer, now: Instant) -> Option<u32> {
    let left = t.remaining(now).filter(|_| t.is_running())?;
    let ms = left.as_nanos().div_ceil(1_000_000).max(1);
    Some(u32::try_from(ms).unwrap_or(u32::MAX))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(n: u64) -> Duration {
        Duration::from_secs(n)
    }

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    #[test]
    fn fr_5_ac3_tooltip_formats() {
        assert_eq!(clock(s(1500), true), "25:00");
        assert_eq!(clock(ms(59_200), true), "1:00");
        assert_eq!(clock(s(59), true), "0:59");
        assert_eq!(clock(ms(300), true), "0:01");
        assert_eq!(clock(Duration::ZERO, true), "0:00");
        assert_eq!(clock(ms(59_900), false), "0:59");
        assert_eq!(clock(s(125 * 60 + 30), false), "125:30");
    }

    #[test]
    fn fr_5_ac3_icon_minutes_then_seconds() {
        let t0 = Instant::now();
        let cd = |remaining: Duration| {
            let total = s(2000 * 60);
            let mut t = Timer::new(Mode::Countdown(total));
            t.toggle(t0);
            icon_value(&t, t0 + (total - remaining))
        };
        assert_eq!(cd(s(25 * 60)), 25);
        assert_eq!(cd(s(24 * 60 + 1)), 25);
        assert_eq!(cd(ms(60_500)), 2);
        assert_eq!(cd(s(60)), 60);
        assert_eq!(cd(ms(59_200)), 60);
        assert_eq!(cd(s(1)), 1);
        assert_eq!(cd(Duration::ZERO), 0);

        let sw = |elapsed: Duration| {
            let mut t = Timer::new(Mode::Stopwatch);
            t.toggle(t0);
            icon_value(&t, t0 + elapsed)
        };
        assert_eq!(sw(Duration::ZERO), 0);
        assert_eq!(sw(ms(59_900)), 59);
        assert_eq!(sw(s(60)), 1);
        assert_eq!(sw(s(1000 * 3600)), 999);
    }

    #[test]
    fn s3c_t10_countdown_ring_shrinks_rounded_up() {
        let t0 = Instant::now();
        let ring = s(3600);
        let mut t = Timer::new(Mode::Countdown(s(600)));
        assert_eq!(ring_level(&t, t0, ring), 100);
        t.toggle(t0);
        assert_eq!(ring_level(&t, t0, ring), 100);
        assert_eq!(ring_level(&t, t0 + s(300), ring), 50);
        assert_eq!(ring_level(&t, t0 + s(599), ring), 1);
        assert_eq!(ring_level(&t, t0 + s(600), ring), 0);
        assert!(t.poll(t0 + s(600)));
        assert_eq!(ring_level(&t, t0 + s(700), ring), 0);
        t.reset(t0 + s(700));
        assert_eq!(ring_level(&t, t0 + s(800), ring), 100);
        let zero = Timer::new(Mode::Countdown(Duration::ZERO));
        assert_eq!(ring_level(&zero, t0, ring), 0);
    }

    #[test]
    fn s3c_t10_stopwatch_ring_grows_and_wraps() {
        let t0 = Instant::now();
        let ring = s(3600);
        let mut t = Timer::new(Mode::Stopwatch);
        assert_eq!(ring_level(&t, t0, ring), 0);
        t.toggle(t0);
        assert_eq!(ring_level(&t, t0 + s(1800), ring), 50);
        assert_eq!(ring_level(&t, t0 + s(3599), ring), 99);
        assert_eq!(ring_level(&t, t0 + s(3600), ring), 0);
        assert_eq!(ring_level(&t, t0 + s(61 * 60), ring), 1);
        t.toggle(t0 + s(1800));
        assert_eq!(ring_level(&t, t0 + s(9999), ring), 50);
        assert_eq!(ring_level(&t, t0, Duration::ZERO), 0);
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

    #[test]
    fn fr_5_ac7_end_delay() {
        let t0 = Instant::now();
        let mut t = Timer::new(Mode::Countdown(Duration::from_secs(600)));
        assert_eq!(end_delay_ms(&t, t0), None); // stopped
        t.toggle(t0);
        assert_eq!(
            end_delay_ms(&t, t0 + Duration::from_millis(1500)),
            Some(598_500)
        );
        let near_end = t0 + Duration::from_secs(600) - Duration::from_micros(200);
        assert_eq!(end_delay_ms(&t, near_end), Some(1));
        // WM_TIMER fired 10 ms before the end: the re-arm waits the rest.
        let early = t0 + Duration::from_secs(600) - Duration::from_millis(10);
        assert_eq!(end_delay_ms(&t, early), Some(10));
        t.toggle(t0 + Duration::from_secs(1));
        assert_eq!(end_delay_ms(&t, t0 + Duration::from_secs(2)), None); // paused
        let mut sw = Timer::new(Mode::Stopwatch);
        sw.toggle(t0);
        assert_eq!(end_delay_ms(&sw, t0), None);
    }
}
