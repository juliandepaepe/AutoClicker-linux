//! Linux and BSD: one window through the X11 protocol. On Wayland that is shown by Xwayland, while clicking and
//! the hotkey go through the desktop portals. Needs no system libraries at all.
mod canvas;
mod dbus;
mod portal;
mod ui;
mod x11;

use crate::app::{App, Event, Hotkey, Input, Notify};
use crate::log;
use crate::settings::Settings;
use canvas::Canvas;
use dbus::Bus;
use std::io::{Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;
use ui::{Key, Ui};
use x11rb::connection::{Connection, RequestConnection};
use x11rb::protocol::xproto::*;
use x11rb::protocol::Event as XEvent;
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;

const APP_ID: &str = "io.autoclicker.AutoClicker";

x11rb::atom_manager! {
    Atoms: AtomsCookie {
        WM_PROTOCOLS, WM_DELETE_WINDOW, _NET_WM_PING, _NET_WM_PID, _NET_WM_NAME, _NET_WM_ICON, UTF8_STRING,
        _NET_WM_STATE, _NET_WM_STATE_ABOVE, _NET_WM_WINDOW_TYPE, _NET_WM_WINDOW_TYPE_NORMAL,
    }
}

fn env(name: &str) -> String {
    std::env::var(name).ok().filter(|v| !v.is_empty()).unwrap_or_else(|| "unknown".into())
}

/// An XDG folder; the specification says relative paths must be ignored.
fn xdg(name: &str, default: &str) -> PathBuf {
    std::env::var_os(name).map(PathBuf::from).filter(|p| p.is_absolute())
        .unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(default))
        .join("AutoClicker")
}

pub fn local_time() -> String {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
    #[allow(deprecated)] // libc will change the size of time_t on musl; the cast is right for both
    let secs = now.as_secs() as libc::time_t;
    // SAFETY: both pointers are valid for the call, and an all-zero tm is a valid value.
    let t = unsafe {
        let mut t: libc::tm = std::mem::zeroed();
        libc::localtime_r(&secs, &mut t);
        t
    };
    format!("{:04}-{:02}-{:02} {:02}:{:02}:{:02}.{:03}", t.tm_year + 1900, t.tm_mon + 1, t.tm_mday, t.tm_hour, t.tm_min, t.tm_sec, now.subsec_millis())
}

pub fn show_error(e: &str) {
    eprintln!("AutoClicker: {e}");
}

/// Written to when the window's thread must look at new events.
static WAKE: AtomicI32 = AtomicI32::new(-1);
static QUIT: AtomicBool = AtomicBool::new(false);

/// SIGTERM, SIGINT, SIGHUP: close normally, so a held mouse button is released first.
extern "C" fn on_signal(_: libc::c_int) {
    QUIT.store(true, Ordering::Relaxed);
    // SAFETY: write is allowed in a signal handler, and the byte outlives the call.
    unsafe { libc::write(WAKE.load(Ordering::Relaxed), b"q".as_ptr().cast(), 1) };
}

fn notifier() -> std::io::Result<(Notify, Receiver<Event>, UnixStream)> {
    let (tx, rx) = channel();
    let (reader, writer) = UnixStream::pair()?;
    reader.set_nonblocking(true)?;
    writer.set_nonblocking(true)?; // full = the window already has a reason to wake up
    WAKE.store(writer.as_raw_fd(), Ordering::Relaxed);
    for sig in [libc::SIGTERM, libc::SIGINT, libc::SIGHUP] {
        // SAFETY: the handler only does what is allowed in a signal handler.
        unsafe { libc::signal(sig, on_signal as extern "C" fn(libc::c_int) as libc::sighandler_t) };
    }
    let notify = Arc::new(move |e| {
        let _ = tx.send(e);
        let _ = (&writer).write(b"e");
    });
    Ok((notify, rx, reader))
}

fn system() -> String {
    let release = std::fs::read_to_string("/etc/os-release").unwrap_or_default();
    let name = release.lines().find_map(|l| l.strip_prefix("PRETTY_NAME=")).map_or(std::env::consts::OS, |n| n.trim_matches('"'));
    let kernel = std::fs::read_to_string("/proc/sys/kernel/osrelease").unwrap_or_else(|_| "unknown".into());
    format!("{name}, kernel {}", kernel.trim())
}

pub fn run() -> Result<(), String> {
    log::init(xdg("XDG_STATE_HOME", ".local/state").join("AutoClicker.log"));
    log::info(format!("==== AutoClicker {} started ====", env!("CARGO_PKG_VERSION")));
    let settings = Settings::load(xdg("XDG_CONFIG_HOME", ".config").join("settings.ini"));
    let (notify, events, wake) = notifier().map_err(|e| e.to_string())?;

    let wayland = env("XDG_SESSION_TYPE") == "wayland" || std::env::var_os("WAYLAND_DISPLAY").is_some();
    let bus = Bus::connect();
    if let (Ok(bus), true) = (&bus, wayland) {
        portal::register(bus, APP_ID);
    }
    let dark = bus.as_ref().is_ok_and(|b| portal::prefers_dark(b));
    let (input, hotkey, portals): (Arc<dyn Input>, Box<dyn Hotkey>, String) = match bus {
        _ if !wayland => (Arc::<x11::XTest>::default(), Box::new(x11::XHotkey::new(notify.clone())), "not needed".into()),
        Ok(bus) => {
            let versions = portal::versions(&bus);
            (Arc::new(portal::PortalInput::new(bus.clone())), Box::new(portal::PortalHotkey::new(bus, notify.clone())), versions)
        }
        Err(e) => {
            log::warn(format!("Clicking on Wayland needs the desktop portals. {e}"));
            (Arc::new(portal::NoPortal), Box::new(portal::NoPortal), "none".into())
        }
    };
    log::info(format!(
        "OS {}, {}, session {}, desktop {}, portals: {portals}",
        system(), std::env::consts::ARCH, env("XDG_SESSION_TYPE"), env("XDG_CURRENT_DESKTOP")
    ));

    let mut window = Window::open(dark).map_err(|e| {
        format!("Can't open the window: {e}.{}", if wayland { " On Wayland, AutoClicker needs Xwayland (package xwayland)." } else { "" })
    })?;
    let mut app = App::new(settings, input, hotkey, notify);
    let result = window.run(&mut app, &events, wake).map_err(|e| format!("The window was closed: {e}"));
    window.ui.commit(&mut app);
    app.close();
    result
}

type XResult<T> = Result<T, Box<dyn std::error::Error>>;

struct Window {
    c: RustConnection,
    id: u32,
    gc: u32,
    depth: u8,
    root: u32,
    atoms: Atoms,
    scale: f32,
    canvas: Canvas,
    ui: Ui,
    keys: GetKeyboardMappingReply,
}

impl Window {
    fn open(dark: bool) -> XResult<Self> {
        let (c, n) = x11rb::connect(None)?;
        let screen = c.setup().roots[n].clone();
        let format = c.setup().pixmap_formats.iter().find(|f| f.depth == screen.root_depth);
        if format.map(|f| f.bits_per_pixel) != Some(32) || c.setup().image_byte_order != ImageOrder::LSB_FIRST {
            return Err("the display doesn't use 32-bit colour".into());
        }
        let scale = scale(&c, screen.root);
        let canvas = Canvas::new(ui::WIDTH, ui::HEIGHT, scale)?;
        let (w, h) = (canvas.width as u16, canvas.height as u16);
        let atoms = Atoms::new(&c)?.reply()?;
        let (id, gc) = (c.generate_id()?, c.generate_id()?);
        let (x, y) = ((screen.width_in_pixels.saturating_sub(w) / 2) as i16, (screen.height_in_pixels.saturating_sub(h) / 2) as i16);
        c.create_window(
            screen.root_depth, id, screen.root, x, y, w, h, 0, WindowClass::INPUT_OUTPUT, screen.root_visual,
            &CreateWindowAux::new().event_mask(
                EventMask::EXPOSURE | EventMask::BUTTON_PRESS | EventMask::POINTER_MOTION | EventMask::LEAVE_WINDOW | EventMask::KEY_PRESS,
            ),
        )?;
        c.create_gc(gc, id, &CreateGCAux::new())?;
        let set = PropMode::REPLACE;
        c.change_property8(set, id, AtomEnum::WM_NAME, AtomEnum::STRING, b"AutoClicker")?;
        c.change_property8(set, id, atoms._NET_WM_NAME, atoms.UTF8_STRING, b"AutoClicker")?;
        // The class matches the .desktop file, so the desktop shows the right icon.
        c.change_property8(set, id, AtomEnum::WM_CLASS, AtomEnum::STRING, format!("autoclicker\0{APP_ID}\0").as_bytes())?;
        c.change_property32(set, id, atoms.WM_PROTOCOLS, AtomEnum::ATOM, &[atoms.WM_DELETE_WINDOW, atoms._NET_WM_PING])?;
        c.change_property32(set, id, atoms._NET_WM_PID, AtomEnum::CARDINAL, &[std::process::id()])?;
        c.change_property32(set, id, atoms._NET_WM_STATE, AtomEnum::ATOM, &[atoms._NET_WM_STATE_ABOVE])?;
        c.change_property32(set, id, atoms._NET_WM_WINDOW_TYPE, AtomEnum::ATOM, &[atoms._NET_WM_WINDOW_TYPE_NORMAL])?;
        let icons: Vec<u32> = [16, 32, 48, 64].into_iter().flat_map(canvas::icon).collect();
        c.change_property32(set, id, atoms._NET_WM_ICON, AtomEnum::CARDINAL, &icons)?;
        // WM_NORMAL_HINTS with only a minimum and maximum size (flags 16 and 32): a fixed size.
        let mut hints = [0u32; 18];
        (hints[0], hints[5], hints[6], hints[7], hints[8]) = (16 | 32, w.into(), h.into(), w.into(), h.into());
        c.change_property32(set, id, AtomEnum::WM_NORMAL_HINTS, AtomEnum::WM_SIZE_HINTS, &hints)?;
        c.map_window(id)?;
        let (min, max) = (c.setup().min_keycode, c.setup().max_keycode);
        let keys = c.get_keyboard_mapping(min, max - min + 1)?.reply()?;
        Ok(Window { id, gc, depth: screen.root_depth, root: screen.root, atoms, scale, canvas, ui: Ui::new(dark), keys, c })
    }

    fn run(&mut self, app: &mut App, events: &Receiver<Event>, mut wake: UnixStream) -> XResult<()> {
        self.draw(app)?;
        loop {
            let mut changed = false;
            let mut buf = [0; 64];
            while matches!(wake.read(&mut buf), Ok(1..)) {}
            if QUIT.load(Ordering::Relaxed) {
                return Ok(());
            }
            while let Ok(e) = events.try_recv() {
                changed = true;
                if let Event::HotkeyPressed = e {
                    self.ui.hotkey_pressed(app);
                } else {
                    app.handle(e);
                }
            }
            while let Some(e) = self.c.poll_for_event()? {
                changed = true;
                if self.x_event(app, e)? {
                    return Ok(());
                }
            }
            if changed || app.running() {
                self.ui.sync(app);
                self.draw(app)?;
                // Drawing may have read new events into the queue, where poll() can't see them.
                if let Some(e) = self.c.poll_for_event()? {
                    if self.x_event(app, e)? {
                        return Ok(());
                    }
                    self.ui.sync(app);
                    self.draw(app)?;
                    continue;
                }
            }
            let fd = |fd| libc::pollfd { fd, events: libc::POLLIN, revents: 0 };
            let mut fds = [fd(self.c.stream().as_raw_fd()), fd(wake.as_raw_fd())];
            // SAFETY: fds is a valid array of two entries for the whole call.
            unsafe { libc::poll(fds.as_mut_ptr(), 2, if app.running() { 100 } else { -1 }) };
        }
    }

    fn draw(&mut self, app: &App) -> XResult<()> {
        self.ui.draw(app, &mut self.canvas);
        let row = self.canvas.width * 4;
        let rows = ((self.c.maximum_request_bytes().min(1 << 20) - 64) / row).max(1); // a request has a maximum size
        for (i, part) in self.canvas.pixels.chunks(rows * row).enumerate() {
            let (w, h) = (self.canvas.width as u16, (part.len() / row) as u16);
            self.c.put_image(ImageFormat::Z_PIXMAP, self.id, self.gc, w, h, 0, (i * rows) as i16, 0, self.depth, part)?;
        }
        self.c.flush()?;
        Ok(())
    }

    /// True = the window must close.
    fn x_event(&mut self, app: &mut App, e: XEvent) -> XResult<bool> {
        let at = |x: i16, y: i16| (x as f32 / self.scale, y as f32 / self.scale);
        match e {
            XEvent::ClientMessage(m) if m.type_ == self.atoms.WM_PROTOCOLS => {
                let data = m.data.as_data32();
                if data[0] == self.atoms.WM_DELETE_WINDOW {
                    return Ok(true);
                }
                if data[0] == self.atoms._NET_WM_PING {
                    let mask = EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY;
                    self.c.send_event(false, self.root, mask, ClientMessageEvent { window: self.root, ..m })?;
                }
            }
            XEvent::MotionNotify(m) => self.ui.mouse_move(at(m.event_x, m.event_y)),
            XEvent::LeaveNotify(_) => self.ui.mouse_move((-1.0, -1.0)),
            XEvent::ButtonPress(b) => {
                let p = at(b.event_x, b.event_y);
                match b.detail {
                    1 => self.ui.click(app, p, &self.canvas),
                    4 | 5 => self.ui.wheel(app, p, b.detail == 4),
                    _ => {}
                }
            }
            XEvent::KeyPress(k) => {
                if let Some(key) = self.translate(k.detail, k.state) {
                    self.ui.key(app, key);
                }
            }
            XEvent::MappingNotify(_) => {
                let (min, max) = (self.c.setup().min_keycode, self.c.setup().max_keycode);
                self.keys = self.c.get_keyboard_mapping(min, max - min + 1)?.reply()?;
            }
            XEvent::Error(e) => log::warn(format!("X11 error: {:?}", e.error_kind)),
            _ => {}
        }
        Ok(false)
    }

    fn translate(&self, keycode: u8, state: KeyButMask) -> Option<Key> {
        let shift = state.contains(KeyButMask::SHIFT);
        if state.intersects(KeyButMask::CONTROL | KeyButMask::MOD1 | KeyButMask::MOD4) {
            return None;
        }
        let per = self.keys.keysyms_per_keycode as usize;
        let syms = self.keys.keysyms.chunks(per.max(1)).nth(keycode.checked_sub(self.c.setup().min_keycode)? as usize)?;
        // The second keyboard layout, if active, is in columns 2 and 3.
        let group = if u16::from(state) >> 13 & 3 == 1 && syms.get(2).is_some_and(|s| *s != 0) { 2 } else { 0 };
        let (plain, shifted) = (*syms.get(group)?, syms.get(group + 1).copied().unwrap_or(0));
        match plain {
            0xff08 => return Some(Key::Backspace),
            0xff09 => return Some(Key::Tab { back: shift }),
            0xff0d | 0xff8d => return Some(Key::Enter),
            0xff1b => return Some(Key::Escape),
            0x20 | 0xff80 => return Some(Key::Space),
            _ => {}
        }
        // The keypad: digits with NumLock, otherwise arrows and so on.
        let numlock = state.contains(KeyButMask::MOD2) != shift;
        let sym = if (0xff95..=0xff9f).contains(&plain) && numlock { shifted } else { plain };
        match sym {
            0xffb0..=0xffb9 => return Some(Key::Char((b'0' + (sym - 0xffb0) as u8) as char)),
            0xffae | 0xffac => return Some(Key::Char('.')),
            0xff50 | 0xff95 => return Some(Key::Home),
            0xff51 | 0xff96 => return Some(Key::Left),
            0xff52 | 0xff97 => return Some(Key::Up),
            0xff53 | 0xff98 => return Some(Key::Right),
            0xff54 | 0xff99 => return Some(Key::Down),
            0xff57 | 0xff9c => return Some(Key::End),
            0xffff | 0xff9f => return Some(Key::Delete),
            _ => {}
        }
        // Fields only take numbers, so on AZERTY the digit row works without Shift too.
        let useful = |s: &u32| (0x30..=0x39).contains(s) || *s == 0x2e || *s == 0x2c;
        let order = if shift { [shifted, plain] } else { [plain, shifted] };
        order.iter().find(|s| useful(s)).and_then(|s| char::from_u32(*s)).map(Key::Char)
    }
}

/// Xft.dpi is what desktops set for large displays; 96 = normal size.
fn scale(c: &RustConnection, root: u32) -> f32 {
    let resources = c.get_property(false, root, AtomEnum::RESOURCE_MANAGER, AtomEnum::STRING, 0, 1 << 16).ok().and_then(|r| r.reply().ok());
    let text = resources.map(|r| String::from_utf8_lossy(&r.value).into_owned()).unwrap_or_default();
    let dpi = text.lines().find_map(|l| l.strip_prefix("Xft.dpi:")).and_then(|v| v.trim().parse::<f32>().ok()).unwrap_or(96.0);
    (dpi / 96.0).clamp(1.0, 4.0)
}
