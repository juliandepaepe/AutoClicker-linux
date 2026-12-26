//! Size-capped log: AutoClicker.log rolls over to AutoClicker.log.1 at 512 KB. Logging never fails loudly.
use std::cell::Cell;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Mutex;

const MAX_BYTES: u64 = 512 * 1024;
static PATH: Mutex<Option<PathBuf>> = Mutex::new(None);
static NEXT_THREAD: AtomicU32 = AtomicU32::new(1);
thread_local!(static THREAD: Cell<u32> = const { Cell::new(0) });

pub fn init(path: PathBuf) {
    if let Some(dir) = path.parent() {
        let _ = fs::create_dir_all(dir);
    }
    if let Ok(mut p) = PATH.lock() {
        *p = Some(path);
    }
}

pub fn info(msg: impl AsRef<str>) {
    write("INFO ", msg.as_ref());
}
pub fn warn(msg: impl AsRef<str>) {
    write("WARN ", msg.as_ref());
}
pub fn error(msg: impl AsRef<str>) {
    write("ERROR", msg.as_ref());
}

fn write(level: &str, msg: &str) {
    let thread = THREAD.with(|t| {
        if t.get() == 0 {
            t.set(NEXT_THREAD.fetch_add(1, Ordering::Relaxed));
        }
        t.get()
    });
    let guard = PATH.lock().unwrap_or_else(|e| e.into_inner());
    let Some(path) = guard.as_ref() else { return };
    if fs::metadata(path).is_ok_and(|m| m.len() >= MAX_BYTES) {
        let mut old = path.clone().into_os_string();
        old.push(".1");
        let _ = fs::remove_file(&old);
        let _ = fs::rename(path, &old);
    }
    let line = format!("{} [{level}] [T{thread}] {msg}{}", crate::platform::local_time(), if cfg!(windows) { "\r\n" } else { "\n" });
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(path) {
        let _ = f.write_all(line.as_bytes());
    }
}
