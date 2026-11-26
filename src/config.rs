//! Settings file model: defaults, clamping, TOML text round trip.

use crate::error::Error;
use serde::{Deserialize, Serialize};

pub const MIN_POLL_MS: u32 = 500;
pub const MAX_POLL_MS: u32 = 10_000;
pub const MIN_GPU_S: u32 = 1;
pub const MAX_GPU_S: u32 = 60;
pub const MIN_MOUSE_S: u32 = 10;
pub const MAX_MOUSE_S: u32 = 600;
pub const MAX_TIMER_MIN: u32 = 999;
pub const MAX_TIMERS: usize = 10;

const DEFAULT_TIMERS: [u32; 6] = [5, 10, 15, 25, 45, 60];

/// Plain keys come before the `icons` table so the TOML output stays valid.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub poll_interval_ms: u32,
    pub gpu_interval_s: u32,
    pub mouse_interval_s: u32,
    pub timer_minutes: Vec<u32>,
    pub icons: Icons,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Icons {
    pub cpu: bool,
    pub ram: bool,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            poll_interval_ms: 1000,
            gpu_interval_s: 2,
            mouse_interval_s: 60,
            timer_minutes: DEFAULT_TIMERS.to_vec(),
            icons: Icons::default(),
        }
    }
}

impl Default for Icons {
    fn default() -> Self {
        Icons {
            cpu: true,
            ram: true,
        }
    }
}

impl Config {
    /// Forces every value into its allowed range.
    pub fn clamped(mut self) -> Config {
        self.poll_interval_ms = self.poll_interval_ms.clamp(MIN_POLL_MS, MAX_POLL_MS);
        self.gpu_interval_s = self.gpu_interval_s.clamp(MIN_GPU_S, MAX_GPU_S);
        self.mouse_interval_s = self.mouse_interval_s.clamp(MIN_MOUSE_S, MAX_MOUSE_S);
        self.timer_minutes.truncate(MAX_TIMERS);
        for m in &mut self.timer_minutes {
            *m = (*m).clamp(1, MAX_TIMER_MIN);
        }
        if self.timer_minutes.is_empty() {
            self.timer_minutes = DEFAULT_TIMERS.to_vec();
        }
        self
    }
}

/// Parses TOML text; missing keys take defaults, values are clamped.
pub fn parse(s: &str) -> Result<Config, toml::de::Error> {
    toml::from_str::<Config>(s).map(Config::clamped)
}

pub fn to_toml(c: &Config) -> Result<String, Error> {
    toml::to_string(c).map_err(|_| Error::Config("cannot serialize settings"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fr_8_ac1_defaults_match_previous_constants() {
        let c = Config::default();
        assert_eq!(c.poll_interval_ms, 1000);
        assert_eq!(c.gpu_interval_s, 2);
        assert_eq!(c.mouse_interval_s, 60);
        assert_eq!(c.timer_minutes, [5, 10, 15, 25, 45, 60]);
        assert!(c.icons.cpu && c.icons.ram);
    }

    #[test]
    fn fr_8_ac3_text_round_trip() {
        let c = Config {
            poll_interval_ms: 750,
            gpu_interval_s: 5,
            mouse_interval_s: 120,
            timer_minutes: vec![3, 90],
            icons: Icons {
                cpu: false,
                ram: true,
            },
        };
        assert_eq!(parse(&to_toml(&c).expect("ok")).expect("ok"), c);
        let d = Config::default();
        assert_eq!(parse(&to_toml(&d).expect("ok")).expect("ok"), d);
    }

    #[test]
    fn fr_8_ac3_partial_file_gets_defaults() {
        assert_eq!(parse("").expect("ok"), Config::default());
        let c = parse("poll_interval_ms = 2000").expect("ok");
        assert_eq!(c.poll_interval_ms, 2000);
        assert_eq!(c.timer_minutes, Config::default().timer_minutes);
        let c = parse("[icons]\nram = false").expect("ok");
        assert!(c.icons.cpu && !c.icons.ram);
        assert_eq!(c.poll_interval_ms, 1000);
    }

    #[test]
    fn fr_8_ac2_out_of_range_clamped() {
        assert_eq!(
            parse("poll_interval_ms = 10").expect("ok").poll_interval_ms,
            500
        );
        assert_eq!(
            parse("poll_interval_ms = 999999")
                .expect("ok")
                .poll_interval_ms,
            10_000
        );
        let c = parse("gpu_interval_s = 0\nmouse_interval_s = 1").expect("ok");
        assert_eq!((c.gpu_interval_s, c.mouse_interval_s), (1, 10));
        let c = parse("gpu_interval_s = 500\nmouse_interval_s = 9999").expect("ok");
        assert_eq!((c.gpu_interval_s, c.mouse_interval_s), (60, 600));
        assert_eq!(
            parse("timer_minutes = [0, 5, 5000]")
                .expect("ok")
                .timer_minutes,
            [1, 5, 999]
        );
        let many = "timer_minutes = [1,2,3,4,5,6,7,8,9,10,11,12]";
        assert_eq!(
            parse(many).expect("ok").timer_minutes,
            [1, 2, 3, 4, 5, 6, 7, 8, 9, 10]
        );
        assert_eq!(
            parse("timer_minutes = []").expect("ok").timer_minutes,
            DEFAULT_TIMERS
        );
    }

    #[test]
    fn fr_8_ac2_wrong_type_is_error() {
        for s in [
            "poll_interval_ms = \"fast\"",
            "poll_interval_ms = -1",
            "timer_minutes = \"5\"",
            "[[[",
        ] {
            assert!(parse(s).is_err(), "{s}");
        }
    }

    #[test]
    fn fr_8_unknown_keys_ignored() {
        assert_eq!(
            parse("foo = 1\n[bar]\nx = 2").expect("ok"),
            Config::default()
        );
    }
}
