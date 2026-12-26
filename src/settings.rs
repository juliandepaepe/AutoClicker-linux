//! settings.ini, in the same format as the C# and Qt versions, so existing settings keep working.
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

/// A number the user can set. Values are whole numbers in units of 10^-decimals, so 0.18 s is stored as 18.
pub struct Spec {
    pub key: &'static str,
    pub label: &'static str,
    pub min: i64,
    pub max: i64,
    pub step: i64,
    pub decimals: u32,
}

pub const INTERVAL: usize = 0;
pub const DELAY: usize = 1;
pub const DURATION: usize = 2;
pub const HOLD: usize = 3;

pub const NUMBERS: [Spec; 4] = [
    Spec { key: "Interval", label: "Click interval (sec):", min: 1, max: 360_000, step: 10, decimals: 2 },
    Spec { key: "Delay", label: "Start delay (sec):", min: 0, max: 36_000, step: 1, decimals: 1 },
    Spec { key: "Duration", label: "Active for (sec, 0 = no limit):", min: 0, max: 86_400, step: 1, decimals: 0 },
    // Games read the mouse once per frame: a click shorter than a frame is missed.
    Spec { key: "Hold", label: "Hold button (ms):", min: 0, max: 1000, step: 5, decimals: 0 },
];
pub const BUTTONS: [&str; 3] = ["Left", "Right", "Middle"];
pub const HOTKEYS: [&str; 12] = ["F1", "F2", "F3", "F4", "F5", "F6", "F7", "F8", "F9", "F10", "F11", "F12"];

impl Spec {
    /// Accepts "0.5" and "0,5"; out-of-range values are clamped. None = not a number.
    pub fn parse(&self, text: &str) -> Option<i64> {
        let v: f64 = text.trim().replace(',', ".").parse().ok()?;
        if !v.is_finite() {
            return None;
        }
        Some(((v * 10f64.powi(self.decimals as i32)).round() as i64).clamp(self.min, self.max))
    }

    /// Fixed number of decimals, for the window: 100 -> "1.00".
    pub fn show(&self, v: i64) -> String {
        if self.decimals == 0 {
            return v.to_string();
        }
        let f = 10i64.pow(self.decimals);
        format!("{}.{:0w$}", v / f, v % f, w = self.decimals as usize)
    }

    /// Without trailing zeros, for the file: 100 -> "1".
    fn store(&self, v: i64) -> String {
        let s = self.show(v);
        if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_string() } else { s }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub numbers: [i64; 4],
    pub button: usize,
    pub hotkey: usize,
    /// Wayland only: lets the desktop remember that clicking is allowed.
    pub restore_token: String,
    pub path: PathBuf,
}

impl Settings {
    pub fn load(path: PathBuf) -> Self {
        let mut s = Settings { numbers: [100, 30, 0, 30], button: 0, hotkey: 5, restore_token: String::new(), path };
        if let Ok(bytes) = fs::read(&s.path) {
            s.read(&String::from_utf8_lossy(&bytes));
        }
        s
    }

    fn read(&mut self, text: &str) {
        for line in text.trim_start_matches('\u{feff}').lines() {
            let Some((k, v)) = line.split_once('=') else { continue };
            let (k, v) = (k.trim(), v.trim());
            if let Some(i) = NUMBERS.iter().position(|n| n.key == k) {
                if let Some(n) = NUMBERS[i].parse(v) {
                    self.numbers[i] = n;
                }
                continue;
            }
            match (k, v.parse::<usize>()) {
                ("Button", Ok(i)) if i < BUTTONS.len() => self.button = i,
                ("Hotkey", Ok(i)) if i < HOTKEYS.len() => self.hotkey = i,
                ("RestoreToken", _) => self.restore_token = v.to_string(),
                _ => {}
            }
        }
    }

    fn text(&self) -> String {
        let n = |i: usize| format!("{}={}\n", NUMBERS[i].key, NUMBERS[i].store(self.numbers[i]));
        let mut s = n(INTERVAL) + &n(DELAY) + &n(DURATION);
        s += &format!("Button={}\nHotkey={}\n", self.button, self.hotkey);
        s += &n(HOLD);
        if !self.restore_token.is_empty() {
            s += &format!("RestoreToken={}\n", self.restore_token);
        }
        s
    }

    /// Writes a temporary file first, so a crash can't leave half a settings file.
    pub fn save(&self) -> io::Result<()> {
        let dir = self.path.parent().unwrap_or(Path::new("."));
        fs::create_dir_all(dir)?;
        let tmp = self.path.with_extension("ini.tmp");
        let mut options = fs::OpenOptions::new();
        options.write(true).create(true).truncate(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        let mut f = options.open(&tmp)?;
        f.write_all(self.text().as_bytes())?;
        f.sync_all()?;
        drop(f);
        fs::rename(&tmp, &self.path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(text: &str) -> Settings {
        let mut s = Settings::load(PathBuf::from("/nonexistent/settings.ini"));
        s.read(text);
        s
    }

    #[test]
    fn reads_files_of_the_old_versions() {
        let s = parse("\u{feff}Interval=0.18\r\nDelay=3.0\r\nDuration=0\r\nButton=2\r\nHotkey=7\r\nHold=30\r\nRestoreToken=a=b\r\n");
        assert_eq!((s.numbers, s.button, s.hotkey, s.restore_token.as_str()), ([18, 30, 0, 30], 2, 7, "a=b"));
    }

    #[test]
    fn bad_values_are_clamped_or_ignored() {
        let s = parse("garbage\nInterval=nan\nDelay=99999\nDuration=-4\nHold=1e300\nHotkey=42\nButton=-1\n=\n");
        assert_eq!((s.numbers, s.button, s.hotkey), ([100, 36_000, 0, 1000], 0, 5));
        assert_eq!(NUMBERS[INTERVAL].parse("0"), Some(1));
        assert_eq!(NUMBERS[INTERVAL].parse("0,5"), Some(50));
        assert_eq!(NUMBERS[INTERVAL].parse(""), None);
    }

    #[test]
    fn writes_and_reads_back() {
        let path = std::env::temp_dir().join(format!("autoclicker-test-{}", std::process::id())).join("settings.ini");
        let mut s = Settings::load(path.clone());
        s.numbers = [18, 5, 60, 0];
        s.restore_token = "token".into();
        s.save().unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "Interval=0.18\nDelay=0.5\nDuration=60\nButton=0\nHotkey=5\nHold=0\nRestoreToken=token\n");
        assert_eq!(Settings::load(path.clone()), s);
        fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }

    #[test]
    fn number_text() {
        assert_eq!(NUMBERS[INTERVAL].show(5), "0.05");
        assert_eq!(NUMBERS[INTERVAL].store(100), "1");
        assert_eq!(NUMBERS[HOLD].store(30), "30");
    }
}
