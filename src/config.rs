//! Settings file model: defaults, clamping, TOML text round trip.

use crate::error::Error;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

pub const MIN_POLL_MS: u32 = 500;
pub const MAX_POLL_MS: u32 = 10_000;
pub const MIN_GPU_S: u32 = 1;
pub const MAX_GPU_S: u32 = 60;
pub const MIN_MOUSE_S: u32 = 10;
pub const MAX_MOUSE_S: u32 = 600;
pub const MAX_TIMER_MIN: u32 = 999;
pub const MAX_TIMERS: usize = 10;
/// Status-colour thresholds: percentages and GPU degrees Celsius (FR-11).
pub const MIN_PERCENT: u32 = 1;
pub const MAX_PERCENT: u32 = 100;
pub const MIN_TEMP_C: u32 = 30;
pub const MAX_TEMP_C: u32 = 120;

/// Stopwatch ring period in minutes (S3C).
pub const MIN_RING_MIN: u32 = 1;

const DEFAULT_TIMERS: [u32; 6] = [5, 10, 15, 25, 45, 60];

/// Plain keys come before the `icons` table so the TOML output stays valid.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub poll_interval_ms: u32,
    pub gpu_interval_s: u32,
    pub mouse_interval_s: u32,
    pub timer_minutes: Vec<u32>,
    /// Shapes: CPU load strictly above this is yellow, strictly above `cpu_crit` red.
    /// Digit colouring (FR-11) comes at a later stage.
    pub cpu_warn: u32,
    pub cpu_crit: u32,
    /// Same for the GPU temperature in °C.
    pub gpu_warn: u32,
    pub gpu_crit: u32,
    /// Shapes: mouse battery at or below `mouse_warn` is yellow, at or below this red
    /// (inclusive). Digit colouring (FR-11) comes at a later stage.
    pub mouse_low: u32,
    /// Icon look: silhouettes (default) or digits.
    #[serde(deserialize_with = "icon_style_lenient")]
    pub icon_style: IconStyle,
    /// RAM load above this is yellow, above `ram_crit` red (shapes only).
    pub ram_warn: u32,
    pub ram_crit: u32,
    /// Mouse battery at or below this is yellow (shapes; `mouse_low` is red).
    pub mouse_warn: u32,
    /// GPU temperature range mapped to the thermometer fill, °C.
    pub gpu_scale_min: u32,
    pub gpu_scale_max: u32,
    /// The stopwatch ring makes one turn in this many minutes.
    pub stopwatch_ring_min: u32,
    pub icons: Icons,
    /// Optional colour overrides per theme; empty means the built-in colours.
    #[serde(skip_serializing_if = "Colors::is_empty")]
    pub colors: Colors,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum IconStyle {
    #[default]
    Shapes,
    Digits,
}

impl IconStyle {
    fn from_name(s: &str) -> Option<IconStyle> {
        match s {
            "shapes" => Some(IconStyle::Shapes),
            "digits" => Some(IconStyle::Digits),
            _ => None,
        }
    }
}

/// An unknown name gives the default (`load` logs it); a non-string stays an error.
fn icon_style_lenient<'de, D: serde::Deserializer<'de>>(d: D) -> Result<IconStyle, D::Error> {
    let s = String::deserialize(d)?;
    Ok(IconStyle::from_name(&s).unwrap_or_default())
}

/// Colour overrides, `0xRRGGBB`; written as `"#RRGGBB"`. A bad string is ignored.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Palette {
    #[serde(with = "hex", skip_serializing_if = "Option::is_none")]
    pub ok: Option<u32>,
    #[serde(with = "hex", skip_serializing_if = "Option::is_none")]
    pub warn: Option<u32>,
    #[serde(with = "hex", skip_serializing_if = "Option::is_none")]
    pub crit: Option<u32>,
    #[serde(with = "hex", skip_serializing_if = "Option::is_none")]
    pub timer: Option<u32>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Colors {
    pub dark: Palette,
    pub light: Palette,
}

impl Colors {
    fn is_empty(&self) -> bool {
        *self == Colors::default()
    }
}

fn parse_hex(s: &str) -> Option<u32> {
    let h = s.strip_prefix('#')?;
    if h.len() != 6 || !h.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    u32::from_str_radix(h, 16).ok()
}

mod hex {
    use super::parse_hex;
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(v: &Option<u32>, s: S) -> Result<S::Ok, S::Error> {
        match v {
            Some(c) => s.serialize_str(&format!("#{c:06X}")),
            None => s.serialize_none(),
        }
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Option<u32>, D::Error> {
        Ok(parse_hex(&String::deserialize(d)?))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Icons {
    pub cpu: bool,
    pub ram: bool,
    pub gpu: bool,
    pub mouse: bool,
    pub timer: bool,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            poll_interval_ms: 1000,
            gpu_interval_s: 2,
            mouse_interval_s: 60,
            timer_minutes: DEFAULT_TIMERS.to_vec(),
            cpu_warn: 90,
            cpu_crit: 95,
            gpu_warn: 80,
            gpu_crit: 90,
            mouse_low: 20,
            icon_style: IconStyle::default(),
            ram_warn: 60,
            ram_crit: 85,
            mouse_warn: 40,
            gpu_scale_min: 30,
            gpu_scale_max: 90,
            stopwatch_ring_min: 60,
            icons: Icons::default(),
            colors: Colors::default(),
        }
    }
}

impl Default for Icons {
    fn default() -> Self {
        Icons {
            cpu: true,
            ram: true,
            gpu: true,
            mouse: true,
            timer: true,
        }
    }
}

impl Config {
    pub fn gpu_interval(&self) -> Duration {
        Duration::from_secs(self.gpu_interval_s.into())
    }

    pub fn mouse_interval(&self) -> Duration {
        Duration::from_secs(self.mouse_interval_s.into())
    }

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
        self.cpu_warn = self.cpu_warn.clamp(MIN_PERCENT, MAX_PERCENT);
        self.cpu_crit = self
            .cpu_crit
            .clamp(MIN_PERCENT, MAX_PERCENT)
            .max(self.cpu_warn);
        self.gpu_warn = self.gpu_warn.clamp(MIN_TEMP_C, MAX_TEMP_C);
        self.gpu_crit = self
            .gpu_crit
            .clamp(MIN_TEMP_C, MAX_TEMP_C)
            .max(self.gpu_warn);
        self.mouse_low = self.mouse_low.clamp(MIN_PERCENT, MAX_PERCENT);
        self.ram_warn = self.ram_warn.clamp(MIN_PERCENT, MAX_PERCENT);
        self.ram_crit = self
            .ram_crit
            .clamp(MIN_PERCENT, MAX_PERCENT)
            .max(self.ram_warn);
        self.mouse_warn = self.mouse_warn.clamp(self.mouse_low, MAX_PERCENT);
        self.gpu_scale_min = self.gpu_scale_min.clamp(MIN_TEMP_C, MAX_TEMP_C - 1);
        self.gpu_scale_max = self.gpu_scale_max.clamp(self.gpu_scale_min + 1, MAX_TEMP_C);
        self.stopwatch_ring_min = self.stopwatch_ring_min.clamp(MIN_RING_MIN, MAX_TIMER_MIN);
        // GPU and mouse may never appear; keep one icon that always can.
        if !self.icons.cpu && !self.icons.ram && !self.icons.timer {
            self.icons.timer = true;
        }
        self
    }
}

/// Parses TOML text; missing keys take defaults, values are not clamped.
fn parse_raw(s: &str) -> Result<Config, toml::de::Error> {
    toml::from_str::<Config>(s)
}

/// `parse_raw` plus clamping.
#[cfg(test)]
fn parse(s: &str) -> Result<Config, toml::de::Error> {
    parse_raw(s).map(Config::clamped)
}

pub fn to_toml(c: &Config) -> Result<String, Error> {
    toml::to_string(c).map_err(|_| Error::Config("cannot serialize settings"))
}

/// `base\traypulse\config.toml`.
pub fn path_in(base: &Path) -> PathBuf {
    base.join("traypulse").join("config.toml")
}

/// `%APPDATA%\traypulse\config.toml`; `None` when the variable is unset.
pub fn default_path() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|b| path_in(Path::new(&b)))
}

/// Reads the settings; never fails. `log` gets (level, message) with level
/// "WARN" or "ERROR".
pub fn load(path: &Path, mut log: impl FnMut(&str, &str)) -> Config {
    let bytes = match fs::read(path) {
        Ok(b) => b,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Config::default(),
        Err(e) => {
            // May be locked rather than corrupt: leave the file alone.
            log("ERROR", &format!("cannot read settings: {e}"));
            return Config::default();
        }
    };
    let raw = std::str::from_utf8(&bytes)
        .map_err(|e| e.to_string())
        .and_then(|s| parse_raw(s).map_err(|e| e.to_string()));
    if let Ok(text) = std::str::from_utf8(&bytes)
        && let Ok(t) = text.parse::<toml::Table>()
        && let Some(toml::Value::String(v)) = t.get("icon_style")
        && IconStyle::from_name(v).is_none()
    {
        log("WARN", "unknown icon_style, using the default");
    }
    match raw {
        Ok(raw) => {
            let c = raw.clone().clamped();
            if c != raw {
                log("WARN", "settings out of range, values clamped");
            }
            c
        }
        Err(e) => {
            let bad = path.with_extension("toml.bad");
            match fs::rename(path, &bad) {
                Ok(()) => log("ERROR", &format!("corrupt settings moved to .bad: {e}")),
                Err(r) => log(
                    "ERROR",
                    &format!("corrupt settings ({e}); rename failed: {r}"),
                ),
            }
            Config::default()
        }
    }
}

/// Writes via a temp file in the same folder, then renames over the target.
pub fn save(path: &Path, c: &Config) -> Result<(), Error> {
    let text = to_toml(c)?;
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("toml.tmp");
    let res = (|| {
        let mut f = fs::File::create(&tmp)?;
        f.write_all(text.as_bytes())?;
        f.sync_all()?;
        drop(f);
        fs::rename(&tmp, path)
    })();
    if res.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    Ok(res?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(test: &str) -> PathBuf {
        let d =
            std::env::temp_dir().join(format!("traypulse-test-{}-cfg-{test}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn fr_8_ac1_path_in_base() {
        let p = path_in(Path::new("C:\\x"));
        assert!(p.ends_with(Path::new("traypulse").join("config.toml")));
        assert!(p.starts_with("C:\\x"));
    }

    #[test]
    fn fr_8_ac2_missing_file_gives_defaults() {
        let dir = temp_dir("missing");
        let mut calls = 0;
        let c = load(&dir.join("config.toml"), |_, _| calls += 1);
        assert_eq!((c, calls), (Config::default(), 0));
        assert!(!dir.exists());
    }

    fn sample() -> Config {
        Config {
            poll_interval_ms: 750,
            timer_minutes: vec![3, 90],
            ..Config::default()
        }
    }

    #[test]
    fn fr_8_ac3_save_load_round_trip() {
        let dir = temp_dir("roundtrip");
        let p = dir.join("sub").join("config.toml");
        save(&p, &sample()).expect("save");
        assert_eq!(load(&p, |_, _| panic!("no log")), sample());
        assert!(!p.with_extension("toml.tmp").exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn fr_8_ac3_save_replaces_existing() {
        let dir = temp_dir("replace");
        let p = dir.join("config.toml");
        save(&p, &Config::default()).expect("first");
        save(&p, &sample()).expect("second");
        assert_eq!(load(&p, |_, _| panic!("no log")), sample());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn fr_8_ac3_partial_file_on_disk_gets_defaults() {
        let dir = temp_dir("partial");
        fs::create_dir_all(&dir).expect("dir");
        let p = dir.join("config.toml");
        fs::write(&p, "poll_interval_ms = 2000").expect("write");
        let c = load(&p, |_, _| panic!("no log"));
        assert_eq!(c.poll_interval_ms, 2000);
        assert_eq!(c.timer_minutes, Config::default().timer_minutes);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn fr_8_ac2_corrupt_file_renamed_to_bad() {
        let dir = temp_dir("corrupt");
        fs::create_dir_all(&dir).expect("dir");
        let p = dir.join("config.toml");
        let bad = dir.join("config.toml.bad");
        let first: &[u8] = &[0xff, 0xfe, 0x00, b'[', b'[', b'['];
        fs::write(&p, first).expect("write");
        let mut lines = Vec::new();
        assert_eq!(
            load(&p, |l, _| lines.push(l.to_string())),
            Config::default()
        );
        assert!(!p.exists());
        assert_eq!(fs::read(&bad).expect("bad"), first);
        assert_eq!(lines, ["ERROR"]);
        fs::write(&p, "[[[").expect("write");
        load(&p, |_, _| {});
        assert_eq!(fs::read(&bad).expect("bad"), b"[[[");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn fr_8_ac2_bad_values_clamped_from_file() {
        let dir = temp_dir("clamp");
        fs::create_dir_all(&dir).expect("dir");
        let p = dir.join("config.toml");
        fs::write(&p, "poll_interval_ms = 1").expect("write");
        let mut lines = Vec::new();
        let c = load(&p, |l, _| lines.push(l.to_string()));
        assert_eq!(c.poll_interval_ms, 500);
        assert!(p.exists() && !dir.join("config.toml.bad").exists());
        assert_eq!(lines, ["WARN"]);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn fr_8_ac2_locked_file_gives_defaults_and_stays() {
        use std::os::windows::fs::OpenOptionsExt;
        let dir = temp_dir("locked");
        fs::create_dir_all(&dir).expect("dir");
        let p = dir.join("config.toml");
        fs::write(&p, "poll_interval_ms = 2000").expect("write");
        let held = fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(&p)
            .expect("lock");
        let mut lines = Vec::new();
        let c = load(&p, |l, _| lines.push(l.to_string()));
        drop(held);
        assert_eq!(c, Config::default());
        assert_eq!(lines, ["ERROR"]);
        assert!(p.exists() && !dir.join("config.toml.bad").exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn fr_8_ac3_save_to_unwritable_path_is_error() {
        let dir = temp_dir("unwritable");
        fs::create_dir_all(&dir).expect("dir");
        let blocker = dir.join("file");
        fs::write(&blocker, "x").expect("blocker");
        assert!(save(&blocker.join("config.toml"), &Config::default()).is_err());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn s3c_t1_defaults() {
        let c = Config::default();
        assert_eq!(c.icon_style, IconStyle::Shapes);
        assert_eq!((c.ram_warn, c.ram_crit, c.mouse_warn), (60, 85, 40));
        assert_eq!((c.gpu_scale_min, c.gpu_scale_max), (30, 90));
        assert_eq!(c.stopwatch_ring_min, 60);
        assert_eq!(c.colors, Colors::default());
        assert_eq!(parse("").expect("ok"), c);
    }

    #[test]
    fn s3c_t1_icon_style_names() {
        assert_eq!(
            parse("icon_style = \"digits\"").expect("ok").icon_style,
            IconStyle::Digits
        );
        assert_eq!(
            parse("icon_style = \"shapes\"").expect("ok").icon_style,
            IconStyle::Shapes
        );
        // Wrong type stays a corrupt file.
        assert!(parse("icon_style = 3").is_err());
    }

    #[test]
    fn s3c_t1_unknown_style_gives_default_and_one_warn() {
        let dir = temp_dir("style");
        fs::create_dir_all(&dir).expect("dir");
        let p = dir.join("config.toml");
        fs::write(&p, "icon_style = \"cubes\"\npoll_interval_ms = 2000").expect("write");
        let mut lines = Vec::new();
        let c = load(&p, |l, _| lines.push(l.to_string()));
        assert_eq!(c.icon_style, IconStyle::Shapes);
        assert_eq!(c.poll_interval_ms, 2000);
        assert_eq!(lines, ["WARN"]);
        assert!(p.exists() && !dir.join("config.toml.bad").exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn s3c_t1_partial_file_and_round_trip() {
        let c = parse("ram_warn = 50\nicon_style = \"digits\"").expect("ok");
        assert_eq!((c.ram_warn, c.ram_crit), (50, 85));
        let c = Config {
            icon_style: IconStyle::Digits,
            ram_warn: 55,
            ram_crit: 70,
            mouse_warn: 50,
            gpu_scale_min: 35,
            gpu_scale_max: 85,
            stopwatch_ring_min: 30,
            colors: Colors {
                dark: Palette {
                    warn: Some(0xFFAA00),
                    ..Palette::default()
                },
                light: Palette::default(),
            },
            ..Config::default()
        };
        let text = to_toml(&c).expect("toml");
        assert!(text.contains("warn = \"#FFAA00\""), "{text}");
        assert_eq!(parse(&text).expect("ok"), c);
        // No override tables when there are no overrides.
        assert!(
            !to_toml(&Config::default())
                .expect("toml")
                .contains("colors")
        );
    }

    #[test]
    fn s3c_t1_clamping() {
        let c = parse("ram_warn = 90\nram_crit = 10\nmouse_low = 30\nmouse_warn = 5").expect("ok");
        assert_eq!((c.ram_warn, c.ram_crit), (90, 90));
        assert_eq!(c.mouse_warn, 30);
        let c = parse("gpu_scale_min = 100\ngpu_scale_max = 40").expect("ok");
        assert!(c.gpu_scale_min < c.gpu_scale_max);
        assert_eq!((c.gpu_scale_min, c.gpu_scale_max), (100, 101));
        let c =
            parse("gpu_scale_min = 1\ngpu_scale_max = 999\nstopwatch_ring_min = 0").expect("ok");
        assert_eq!((c.gpu_scale_min, c.gpu_scale_max), (30, 120));
        assert_eq!(c.stopwatch_ring_min, 1);
        let c = parse("gpu_scale_min = 500\ngpu_scale_max = 500").expect("ok");
        assert_eq!((c.gpu_scale_min, c.gpu_scale_max), (119, 120));
    }

    #[test]
    fn s3c_t1_colours_and_bad_strings() {
        let c = parse("[colors.light]\nok = \"#00aa00\"\ncrit = \"red\"\nwarn = \"#12345\"")
            .expect("ok");
        assert_eq!(c.colors.light.ok, Some(0x00AA00));
        assert_eq!((c.colors.light.crit, c.colors.light.warn), (None, None));
        assert_eq!(c.colors.dark, Palette::default());
    }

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
    fn fr_11_ac2_threshold_defaults() {
        let c = Config::default();
        assert_eq!((c.cpu_warn, c.cpu_crit), (90, 95));
        assert_eq!((c.gpu_warn, c.gpu_crit), (80, 90));
        assert_eq!(c.mouse_low, 20);
    }

    #[test]
    fn fr_11_ac2_thresholds_from_file_and_partial() {
        let c = parse("cpu_warn = 70\ngpu_crit = 100").expect("ok");
        assert_eq!((c.cpu_warn, c.cpu_crit), (70, 95));
        assert_eq!((c.gpu_warn, c.gpu_crit), (80, 100));
        assert_eq!(c.mouse_low, 20);
        // Round trip keeps changed thresholds, and the plain keys stay before `[icons]`.
        let c = Config {
            cpu_warn: 60,
            cpu_crit: 80,
            gpu_warn: 70,
            gpu_crit: 85,
            mouse_low: 35,
            ..Config::default()
        };
        assert_eq!(parse(&to_toml(&c).expect("ok")).expect("ok"), c);
    }

    #[test]
    fn fr_11_ac2_thresholds_clamped() {
        let c = parse("cpu_warn = 0\ncpu_crit = 500\nmouse_low = 0").expect("ok");
        assert_eq!((c.cpu_warn, c.cpu_crit, c.mouse_low), (1, 100, 1));
        let c = parse("gpu_warn = 5\ngpu_crit = 999\nmouse_low = 500").expect("ok");
        assert_eq!((c.gpu_warn, c.gpu_crit, c.mouse_low), (30, 120, 100));
        // crit below warn is lifted to warn.
        let c = parse("cpu_warn = 90\ncpu_crit = 50\ngpu_warn = 85\ngpu_crit = 40").expect("ok");
        assert_eq!((c.cpu_warn, c.cpu_crit), (90, 90));
        assert_eq!((c.gpu_warn, c.gpu_crit), (85, 85));
    }

    #[test]
    fn fr_11_ac2_clamped_thresholds_are_logged_on_load() {
        let dir = temp_dir("fr11-clamp");
        let path = path_in(&dir);
        fs::create_dir_all(path.parent().expect("parent")).expect("dir");
        fs::write(&path, "cpu_warn = 0").expect("write");
        let mut lines = Vec::new();
        let c = load(&path, |l, m| lines.push(format!("{l}: {m}")));
        assert_eq!(c.cpu_warn, 1);
        assert_eq!(lines, ["WARN: settings out of range, values clamped"]);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn fr_8_ac1_source_intervals_follow_config() {
        let d = Config::default();
        assert_eq!(d.gpu_interval(), Duration::from_secs(2));
        assert_eq!(d.mouse_interval(), Duration::from_secs(60));
        let c = parse("gpu_interval_s = 5\nmouse_interval_s = 120").expect("ok");
        assert_eq!(c.gpu_interval(), Duration::from_secs(5));
        assert_eq!(c.mouse_interval(), Duration::from_secs(120));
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
                gpu: false,
                mouse: false,
                timer: true,
            },
            ..Config::default()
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

    #[test]
    fn fr_13_ac2_icons_defaults_true() {
        let i = Config::default().icons;
        assert!(i.cpu && i.ram && i.gpu && i.mouse && i.timer);
        let c = parse(
            "[icons]
cpu = false",
        )
        .expect("ok");
        assert!(!c.icons.cpu && c.icons.ram && c.icons.gpu && c.icons.mouse && c.icons.timer);
    }

    #[test]
    fn fr_13_ac2_icons_round_trip() {
        let c = Config {
            icons: Icons {
                cpu: false,
                ram: true,
                gpu: false,
                mouse: false,
                timer: true,
            },
            ..Config::default()
        };
        assert_eq!(parse(&to_toml(&c).expect("ok")).expect("ok"), c);
    }

    #[test]
    fn fr_13_ac2_all_always_on_icons_off_keeps_timer() {
        let dir = temp_dir("fr13-icons");
        let path = path_in(&dir);
        fs::create_dir_all(path.parent().expect("parent")).expect("dir");
        fs::write(
            &path,
            "[icons]
cpu = false
ram = false
timer = false
gpu = false",
        )
        .expect("write");
        let mut lines = Vec::new();
        let c = load(&path, |l, m| lines.push(format!("{l}: {m}")));
        assert!(c.icons.timer && !c.icons.cpu && !c.icons.ram);
        assert!(!c.icons.gpu && c.icons.mouse);
        assert_eq!(lines, ["WARN: settings out of range, values clamped"]);
        let _ = fs::remove_dir_all(dir);
    }
}
