//! X11 sessions: clicking with the XTest extension and the hotkey with a key grab.
use crate::app::{Event, Hotkey, Input, Notify};
use crate::log;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, OnceLock};
use x11rb::connection::Connection;
use x11rb::errors::ReplyError;
use x11rb::protocol::xproto::{self, ConnectionExt as _, GrabMode, ModMask};
use x11rb::protocol::xtest::ConnectionExt as _;
use x11rb::protocol::{ErrorKind, Event as XEvent};
use x11rb::rust_connection::RustConnection;

const BUTTONS: [u8; 3] = [1, 3, 2]; // left, right, middle

#[derive(Default)]
pub struct XTest(OnceLock<(RustConnection, u32)>);

impl XTest {
    fn open(&self) -> Result<(), String> {
        if self.0.get().is_none() {
            let (c, screen) = x11rb::connect(None).map_err(|e| format!("Cannot open X display: {e}"))?;
            c.xtest_get_version(2, 2).ok().and_then(|r| r.reply().ok()).ok_or("XTest extension not available")?;
            let root = c.setup().roots[screen].root;
            let _ = self.0.set((c, root));
        }
        Ok(())
    }
}

impl Input for XTest {
    fn name(&self) -> &'static str {
        "XTest"
    }

    fn prepare(self: Arc<Self>, _: String, notify: Notify) {
        notify(Event::Prepared(self.open()));
    }

    fn button(&self, button: usize, down: bool) -> Result<(), String> {
        let (c, root) = self.0.get().ok_or("XTest is not ready")?;
        let kind = if down { xproto::BUTTON_PRESS_EVENT } else { xproto::BUTTON_RELEASE_EVENT };
        c.xtest_fake_input(kind, BUTTONS[button], x11rb::CURRENT_TIME, *root, 0, 0, 0).map(|r| r.ignore_error())
            .and_then(|()| c.flush())
            .map_err(|e| format!("Could not send the click: {e}"))
    }
}

pub struct XHotkey {
    connection: Option<(Arc<RustConnection>, u32)>,
    keycode: Arc<AtomicU8>,
    notify: Notify,
}

fn modifiers() -> [ModMask; 4] {
    [ModMask::from(0u16), ModMask::M2, ModMask::LOCK, ModMask::M2 | ModMask::LOCK] // plain, NumLock, CapsLock, both
}

impl XHotkey {
    pub fn new(notify: Notify) -> Self {
        XHotkey { connection: None, keycode: Arc::default(), notify }
    }

    fn open(&mut self) -> Result<(Arc<RustConnection>, u32), String> {
        if let Some(c) = &self.connection {
            return Ok(c.clone());
        }
        let (c, screen) = x11rb::connect(None).map_err(|e| format!("Cannot open X display: {e}"))?;
        let root = c.setup().roots[screen].root;
        let c = Arc::new(c);
        let (conn, keycode, notify) = (c.clone(), self.keycode.clone(), self.notify.clone());
        std::thread::spawn(move || {
            let mut released = None;
            loop {
                match conn.wait_for_event() {
                    // Holding the key repeats it as release + press with the same time: that is still one press.
                    Ok(XEvent::KeyPress(e)) if e.detail == keycode.load(Ordering::Relaxed) => {
                        if released != Some(e.time) {
                            notify(Event::HotkeyPressed);
                        }
                    }
                    Ok(XEvent::KeyRelease(e)) => released = Some(e.time),
                    Ok(_) => {}
                    Err(e) => return log::warn(format!("Hotkey connection ended: {e}")),
                }
            }
        });
        self.connection = Some((c.clone(), root));
        Ok((c, root))
    }
}

fn ungrab(c: &RustConnection, root: u32, keycode: u8) {
    for m in modifiers() {
        let _ = c.ungrab_key(keycode, root, m);
    }
    let _ = c.flush();
}

impl Hotkey for XHotkey {
    fn name(&self) -> &'static str {
        "XGrabKey"
    }

    fn bind(&mut self, key: usize) -> Result<(), String> {
        let (c, root) = self.open()?;
        let old = self.keycode.swap(0, Ordering::Relaxed);
        if old != 0 {
            ungrab(&c, root, old);
        }
        let keysym = 0xffbe + key as u32; // XK_F1
        let keycode = find_keycode(&c, keysym).ok_or_else(|| format!("This keyboard has no F{}", key + 1))?;
        for m in modifiers() {
            let r = c.grab_key(false, root, m, keycode, GrabMode::ASYNC, GrabMode::ASYNC).map_err(ReplyError::from).and_then(|r| r.check());
            if let Err(e) = r {
                ungrab(&c, root, keycode);
                return Err(match e {
                    ReplyError::X11Error(x) if x.error_kind == ErrorKind::Access => format!("Hotkey F{} is in use by another app", key + 1),
                    e => format!("Hotkey: {e}"),
                });
            }
        }
        self.keycode.store(keycode, Ordering::Relaxed);
        Ok(())
    }
}

fn find_keycode(c: &RustConnection, keysym: u32) -> Option<u8> {
    let (min, max) = (c.setup().min_keycode, c.setup().max_keycode);
    let map = c.get_keyboard_mapping(min, max - min + 1).ok()?.reply().ok()?;
    let per = map.keysyms_per_keycode.max(1) as usize;
    // Unshifted meaning first: F-keys can also appear as a shifted symbol of another key.
    (0..per).find_map(|col| map.keysyms.chunks(per).position(|k| k.get(col) == Some(&keysym))).map(|i| min + i as u8)
}
