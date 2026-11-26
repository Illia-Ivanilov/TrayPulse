//! Mouse battery through the 2.4 GHz dongle (FR-7). Pure parts: report 4
//! parser, message codec and the source trait the thread loop runs over.

// Nothing calls this module until the thread is wired in (S7-T7).
#![allow(dead_code)]

use std::time::Duration;

use crate::error::Error;

/// Hellyberry HM47 Pro dongle (a device table is stage 12).
pub const VID: u16 = 0x379A;
pub const PID: u16 = 0xA205;
pub const USAGE_PAGE: u16 = 0x000A;
pub const USAGE: u16 = 0x00;
pub const REPORT_BATTERY: u8 = 0x04;
pub const FEATURE_POLL: u8 = 0x05;
/// GET poll and re-search period (constant until stage 8).
pub const MOUSE_INTERVAL: Duration = Duration::from_secs(60);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MouseState {
    pub connected: bool,
    pub percent: u8,
    pub charging: bool,
}

/// Parse a report 4 (the buffer may be zero-padded to the collection length).
pub fn parse_report4(r: &[u8]) -> Option<MouseState> {
    if r.len() < 6 || r[0] != REPORT_BATTERY || r[4] > 100 {
        return None;
    }
    Some(MouseState {
        connected: r[1] != 0,
        percent: r[4],
        charging: r[5] == 1,
    })
}

/// What the thread tells the main thread.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Update {
    /// No dongle at start: the icon stays hidden.
    Absent,
    /// Dongle gone or read failed: show a dash.
    Lost,
    State(MouseState),
}

const KIND_ABSENT: usize = 0;
const KIND_LOST: usize = 1;
const KIND_STATE: usize = 2;

/// Pack into `wparam`: bits 0-1 kind, bit 2 connected, bit 3 charging, bits 8-15 percent.
pub fn encode(u: Update) -> usize {
    match u {
        Update::Absent => KIND_ABSENT,
        Update::Lost => KIND_LOST,
        Update::State(s) => {
            KIND_STATE
                | (usize::from(s.connected) << 2)
                | (usize::from(s.charging) << 3)
                | (usize::from(s.percent) << 8)
        }
    }
}

pub fn decode(w: usize) -> Option<Update> {
    match w & 3 {
        KIND_ABSENT if w == KIND_ABSENT => Some(Update::Absent),
        KIND_LOST if w == KIND_LOST => Some(Update::Lost),
        KIND_STATE if w >> 16 == 0 && w & 0xF0 == 0 => {
            let percent = (w >> 8) as u8;
            (percent <= 100).then_some(Update::State(MouseState {
                connected: w & 4 != 0,
                percent,
                charging: w & 8 != 0,
            }))
        }
        _ => None,
    }
}

pub enum Wait {
    Report(Vec<u8>),
    Timeout,
    Stop,
}

/// The device side of the thread loop; faked in tests.
pub trait MouseSource {
    fn open(&mut self) -> Result<(), Error>;
    fn close(&mut self);
    /// Ask the dongle for a fresh report 4 (GET 0x05).
    fn request(&mut self) -> Result<(), Error>;
    /// Wait for a report, the timeout or the stop signal. On a closed source
    /// only the stop signal and the timeout can happen.
    fn wait(&mut self, timeout: Duration) -> Result<Wait, Error>;
}

#[cfg(test)]
mod tests {
    use super::*;

    const ASLEEP: [u8; 10] = [0x04, 0x00, 0x04, 0x02, 0x28, 0x00, 0x00, 0x00, 0x01, 0x95];

    #[test]
    fn fr_7_ac4_parse_real_reports() {
        let r = [0x04, 0x01, 0x02, 0x02, 0x28, 0x00, 0x00, 0x00, 0x01, 0x95];
        let s = parse_report4(&r).expect("parses");
        assert_eq!((s.connected, s.percent, s.charging), (true, 40, false));
        let r = [0x04, 0x01, 0x02, 0x02, 0x64, 0x01, 0x00, 0x00, 0x01, 0x95];
        let s = parse_report4(&r).expect("parses");
        assert_eq!((s.connected, s.percent, s.charging), (true, 100, true));
        assert!(!parse_report4(&ASLEEP).expect("parses").connected);
    }

    #[test]
    fn fr_7_ac4_parse_rejects() {
        assert_eq!(parse_report4(&[0x05, 1, 2, 2, 0x28, 0]), None);
        assert_eq!(parse_report4(&[0x04, 1, 2, 2, 0x28]), None);
        assert_eq!(parse_report4(&[]), None);
        assert_eq!(parse_report4(&[0x04, 1, 2, 2, 0xC8, 0]), None);
        let mut full = [0u8; 31];
        full[..10].copy_from_slice(&ASLEEP);
        assert_eq!(parse_report4(&full).expect("parses").percent, 40);
    }

    #[test]
    fn fr_7_update_wparam_round_trip() {
        let mut all = vec![Update::Absent, Update::Lost];
        for percent in [0, 40, 100] {
            for connected in [false, true] {
                for charging in [false, true] {
                    all.push(Update::State(MouseState {
                        connected,
                        percent,
                        charging,
                    }));
                }
            }
        }
        for u in all {
            assert_eq!(decode(encode(u)), Some(u));
        }
        assert_eq!(decode(3), None);
        assert_eq!(decode(KIND_STATE | (101 << 8)), None);
        assert_eq!(decode(KIND_STATE | (1 << 20)), None);
        assert_eq!(decode(KIND_LOST | (1 << 8)), None);
    }
}
