//! Mouse battery through the 2.4 GHz dongle (FR-7). Pure parts: report 4
//! parser, message codec and the source trait the thread loop runs over.

// Nothing calls this module until the thread is wired in (S7-T7).
#![allow(dead_code)]

use std::time::Duration;

use windows::Win32::Devices::DeviceAndDriverInstallation::{
    CM_GET_DEVICE_INTERFACE_LIST_PRESENT, CM_Get_Device_Interface_List_SizeW,
    CM_Get_Device_Interface_ListW, CR_BUFFER_SMALL, CR_SUCCESS,
};
use windows::Win32::Devices::HumanInterfaceDevice::{
    HIDP_CAPS, HIDP_STATUS_SUCCESS, HidD_FreePreparsedData, HidD_GetHidGuid, HidD_GetPreparsedData,
    HidP_GetCaps, PHIDP_PREPARSED_DATA,
};
use windows::Win32::Foundation::{CloseHandle, GENERIC_READ, HANDLE};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_FLAG_OVERLAPPED, FILE_FLAGS_AND_ATTRIBUTES, FILE_SHARE_READ,
    FILE_SHARE_WRITE, OPEN_EXISTING,
};
use windows::core::PCWSTR;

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

/// File or event handle closed on drop.
struct OwnedHandle(HANDLE);

impl Drop for OwnedHandle {
    fn drop(&mut self) {
        // SAFETY: the handle was returned by CreateFileW/CreateEventW, is owned only by
        // this value and is closed exactly once here.
        let _ = unsafe { CloseHandle(self.0) };
    }
}

/// HID preparsed data freed on drop.
struct Preparsed(PHIDP_PREPARSED_DATA);

impl Drop for Preparsed {
    fn drop(&mut self) {
        // SAFETY: the pointer came from a successful HidD_GetPreparsedData and is freed once.
        let _ = unsafe { HidD_FreePreparsedData(self.0) };
    }
}

/// Split a NUL-separated list (ends with a double NUL); entries stay NUL-terminated.
fn split_multi_sz(l: &[u16]) -> Vec<Vec<u16>> {
    l.split(|&c| c == 0)
        .filter(|s| !s.is_empty())
        .map(|s| {
            let mut v = s.to_vec();
            v.push(0);
            v
        })
        .collect()
}

/// The dongle's VID/PID in a HID interface path (case-insensitive, whole PID).
fn is_dongle(path: &str) -> bool {
    let needle = format!("vid_{VID:04x}&pid_{PID:04x}");
    let p = path.to_ascii_lowercase();
    p.find(&needle)
        .is_some_and(|i| !p[i + needle.len()..].starts_with(|c: char| c.is_ascii_hexdigit()))
}

/// The parts of `HIDP_CAPS` the choice of collections needs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Caps {
    usage_page: u16,
    usage: u16,
    input_len: u16,
    feature_len: u16,
}

/// Indices of the input collection (Col04) and the feature collection (Col05).
fn pick(caps: &[Caps]) -> Option<(usize, usize)> {
    let ours = |c: &Caps| c.usage_page == USAGE_PAGE && c.usage == USAGE;
    let input = caps.iter().position(|c| ours(c) && c.input_len > 0)?;
    let feature = caps
        .iter()
        .enumerate()
        .position(|(i, c)| i != input && ours(c) && c.feature_len > 0)?;
    Some((input, feature))
}

/// NUL-terminated paths of all present HID interfaces.
fn interfaces() -> Result<Vec<Vec<u16>>, Error> {
    // SAFETY: no arguments.
    let guid = unsafe { HidD_GetHidGuid() };
    for _ in 0..3 {
        let mut len = 0u32;
        // SAFETY: `len` and `guid` outlive the call; a null device id means all devices.
        let r = unsafe {
            CM_Get_Device_Interface_List_SizeW(
                &mut len,
                &guid,
                PCWSTR::null(),
                CM_GET_DEVICE_INTERFACE_LIST_PRESENT,
            )
        };
        if r != CR_SUCCESS {
            return Err(Error::Mouse("cannot size the HID interface list"));
        }
        let mut buf = vec![0u16; len as usize];
        // SAFETY: `buf` has the `len` UTF-16 units the size call asked for.
        let r = unsafe {
            CM_Get_Device_Interface_ListW(
                &guid,
                PCWSTR::null(),
                &mut buf,
                CM_GET_DEVICE_INTERFACE_LIST_PRESENT,
            )
        };
        if r == CR_SUCCESS {
            return Ok(split_multi_sz(&buf));
        }
        if r != CR_BUFFER_SMALL {
            return Err(Error::Mouse("cannot list HID interfaces"));
        }
    }
    Err(Error::Mouse("HID interface list keeps changing"))
}

/// Read-only open (AC2); `path` must be NUL-terminated.
fn open_path(path: &[u16], overlapped: bool) -> Result<OwnedHandle, Error> {
    let flags = if overlapped {
        FILE_FLAG_OVERLAPPED
    } else {
        FILE_FLAGS_AND_ATTRIBUTES(0)
    };
    // SAFETY: `path` is NUL-terminated (split_multi_sz) and outlives the call.
    let h = unsafe {
        CreateFileW(
            PCWSTR(path.as_ptr()),
            GENERIC_READ.0,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            None,
            OPEN_EXISTING,
            flags,
            None,
        )
    }?;
    Ok(OwnedHandle(h))
}

fn caps(h: &OwnedHandle) -> Result<Caps, Error> {
    let mut pd = PHIDP_PREPARSED_DATA::default();
    // SAFETY: `h` is an open HID handle; `pd` is an out pointer.
    if !unsafe { HidD_GetPreparsedData(h.0, &mut pd) } {
        return Err(windows::core::Error::from_thread().into());
    }
    let pd = Preparsed(pd);
    let mut c = HIDP_CAPS::default();
    // SAFETY: `pd` is valid preparsed data (freed only on drop); `c` is an out struct.
    if unsafe { HidP_GetCaps(pd.0, &mut c) } != HIDP_STATUS_SUCCESS {
        return Err(Error::Mouse("HidP_GetCaps failed"));
    }
    Ok(Caps {
        usage_page: c.UsagePage,
        usage: c.Usage,
        input_len: c.InputReportByteLength,
        feature_len: c.FeatureReportByteLength,
    })
}

/// The two open collections; lengths come from the caps (AC1). Handles close on drop.
struct Open {
    /// Col04, overlapped: report 4 arrives here.
    input: OwnedHandle,
    /// Col05: GET 0x05 goes here.
    feature: OwnedHandle,
    input_len: usize,
    feature_len: usize,
}

pub struct HidDongle {
    /// Stop event, owned by the main thread's `MouseThread` (S7-T7).
    stop: HANDLE,
    dev: Option<Open>,
}

impl HidDongle {
    pub fn new(stop: HANDLE) -> HidDongle {
        HidDongle { stop, dev: None }
    }

    /// Find the dongle by VID/PID and open Col04 (overlapped) and Col05.
    fn open_device() -> Result<Open, Error> {
        let mut found = Vec::new();
        for path in interfaces()? {
            let s = String::from_utf16_lossy(&path[..path.len() - 1]);
            if !is_dongle(&s) {
                continue;
            }
            // Collections we may not open (the system mouse one) are skipped.
            if let Ok(c) = open_path(&path, false).and_then(|h| caps(&h)) {
                found.push((path, c));
            }
        }
        let all: Vec<Caps> = found.iter().map(|f| f.1).collect();
        let (i, f) = pick(&all).ok_or(Error::Mouse("dongle not found"))?;
        let input = open_path(&found[i].0, true)?;
        let feature = open_path(&found[f].0, false)?;
        Ok(Open {
            input,
            feature,
            input_len: usize::from(all[i].input_len),
            feature_len: usize::from(all[f].feature_len),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn w(s: &str) -> Vec<u16> {
        s.encode_utf16().collect()
    }

    #[test]
    fn fr_7_ac1_split_multi_sz() {
        let l = [w("ab"), vec![0], w("c"), vec![0, 0]].concat();
        assert_eq!(split_multi_sz(&l), vec![vec![97, 98, 0], vec![99, 0]]);
        assert!(split_multi_sz(&[0]).is_empty());
        assert!(split_multi_sz(&[0, 0]).is_empty());
        assert!(split_multi_sz(&[]).is_empty());
        assert_eq!(split_multi_sz(&w("ab")), vec![vec![97, 98, 0]]);
    }

    #[test]
    fn fr_7_ac1_is_dongle() {
        assert!(is_dongle(
            r"\\?\HID#VID_379A&PID_A205&MI_01&Col04#7&1#{4d1e55b2}"
        ));
        assert!(is_dongle(
            r"\\?\hid#vid_379a&pid_a205&mi_01&col05#7&2#{4d1e55b2}"
        ));
        assert!(is_dongle("vid_379a&pid_a205"));
        assert!(!is_dongle(r"\\?\HID#VID_046D&PID_C52B&MI_01"));
        assert!(!is_dongle(r"\\?\HID#VID_379A&PID_A2050&MI_01"));
        assert!(!is_dongle(r"\\?\HID#VID_379A&PID_A206&MI_01"));
        assert!(!is_dongle(""));
    }

    #[test]
    fn fr_7_ac1_pick_collections() {
        let c = |page, input_len, feature_len| Caps {
            usage_page: page,
            usage: USAGE,
            input_len,
            feature_len,
        };
        let col4 = c(USAGE_PAGE, 31, 0);
        let col5 = c(USAGE_PAGE, 0, 32);
        assert_eq!(pick(&[col4, col5]), Some((0, 1)));
        assert_eq!(pick(&[col5, col4]), Some((1, 0)));
        assert_eq!(pick(&[c(1, 0, 0), col5, c(1, 8, 0), col4]), Some((3, 1)));
        assert_eq!(pick(&[c(1, 31, 0), c(1, 0, 32)]), None);
        assert_eq!(pick(&[col4]), None);
        assert_eq!(pick(&[col5]), None);
        assert_eq!(pick(&[]), None);
        // One collection with both lengths is not enough: the two must differ.
        assert_eq!(pick(&[c(USAGE_PAGE, 31, 32)]), None);
    }

    #[test]
    fn fr_7_ac2_no_handle_leak_after_1000_open_close() {
        use windows::Win32::System::Threading::{
            CreateEventW, GetCurrentProcess, GetProcessHandleCount,
        };
        let count = || {
            let mut n = 0;
            // SAFETY: valid pseudo handle and out pointer.
            unsafe { GetProcessHandleCount(GetCurrentProcess(), &mut n) }.expect("handle count");
            n
        };
        let before = count();
        for _ in 0..1000 {
            // Without the dongle only enumeration and the error path run.
            drop(HidDongle::open_device());
            // SAFETY: no security attributes, unnamed event; owned right away.
            let e = unsafe { CreateEventW(None, true, false, PCWSTR::null()) }.expect("event");
            drop(OwnedHandle(e));
        }
        // Slack for handles of other test threads; a leak would add ~1000 or more.
        assert!(count() <= before + 200, "{} -> {}", before, count());
    }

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
