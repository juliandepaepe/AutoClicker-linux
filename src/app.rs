//! What the app does, without any window code: the same on every system.
use crate::clicker::{Clicker, Params};
use crate::log;
use crate::settings::{Settings, DELAY, DURATION, HOLD, HOTKEYS, INTERVAL};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Sent to the window's thread from anywhere.
#[derive(Debug)]
#[cfg_attr(any(windows, target_os = "macos"), allow(dead_code))] // some only come from the Linux portals
pub enum Event {
    Status(String),
    /// The start delay is over.
    ClickingStarted(Instant),
    Finished { status: String, active: Duration },
    HotkeyPressed,
    /// The key the desktop really assigned.
    HotkeyBound(String),
    HotkeyFailed(String),
    RestoreToken(String),
    /// Answer to Input::prepare.
    Prepared(Result<(), String>),
}

pub type Notify = Arc<dyn Fn(Event) + Send + Sync>;

/// Sends mouse buttons: 0 = left, 1 = right, 2 = middle.
pub trait Input: Send + Sync {
    fn name(&self) -> &'static str;
    /// Gets permission to click if that is needed; answers with Event::Prepared.
    fn prepare(self: Arc<Self>, restore_token: String, notify: Notify);
    fn button(&self, button: usize, down: bool) -> Result<(), String>;
    /// The window that receives the clicks, for the log.
    fn foreground(&self) -> String {
        "n/a".into()
    }
    fn shutdown(&self) {}
}

pub trait Hotkey {
    fn name(&self) -> &'static str;
    /// 0 = F1 .. 11 = F12. Err = failed right away; portals answer later with an event.
    fn bind(&mut self, key: usize) -> Result<(), String>;
}

pub struct App {
    pub settings: Settings,
    pub status: String,
    input: Arc<dyn Input>,
    hotkey: Box<dyn Hotkey>,
    notify: Notify,
    clicker: Option<Clicker>,
    waiting: bool,
    hotkey_text: String,
    started: Option<Instant>,
    active: Duration,
}

impl App {
    pub fn new(settings: Settings, input: Arc<dyn Input>, hotkey: Box<dyn Hotkey>, notify: Notify) -> Self {
        let mut app = App {
            settings, input, hotkey, notify,
            status: "Stopped".into(),
            clicker: None,
            waiting: false,
            hotkey_text: String::new(),
            started: None,
            active: Duration::ZERO,
        };
        log::info(format!("Clicking via {}", app.input.name()));
        app.bind_hotkey();
        app
    }

    pub fn running(&self) -> bool {
        self.clicker.is_some()
    }

    pub fn button_text(&self) -> String {
        if self.running() { format!("Stop ({})", self.hotkey_text) } else { "Start".into() }
    }

    pub fn active_text(&self) -> String {
        let s = self.started.map_or(self.active, |t| t.elapsed()).as_secs();
        format!("Active: {} min {} sec ({s} seconds)", s / 60, s % 60)
    }

    pub fn set_number(&mut self, i: usize, value: i64) {
        if self.settings.numbers[i] != value {
            self.settings.numbers[i] = value;
            self.save();
        }
    }

    pub fn set_button(&mut self, i: usize) {
        self.settings.button = i;
        self.save();
    }

    pub fn set_hotkey(&mut self, i: usize) {
        if self.settings.hotkey != i {
            self.settings.hotkey = i;
            self.save();
            self.bind_hotkey();
        }
    }

    fn save(&mut self) {
        if let Err(e) = self.settings.save() {
            self.status = "Could not save settings".into();
            log::warn(format!("Saving settings failed: {}: {e}", self.settings.path.display()));
        }
    }

    fn bind_hotkey(&mut self) {
        let key = HOTKEYS[self.settings.hotkey];
        self.hotkey_text = key.into();
        match self.hotkey.bind(self.settings.hotkey) {
            Ok(()) => log::info(format!("Hotkey {key} requested via {}", self.hotkey.name())),
            Err(e) => {
                log::warn(format!("Hotkey {key} could not be registered: {e}"));
                self.status = e;
            }
        }
    }

    /// The button and the hotkey.
    pub fn toggle(&mut self) {
        if let Some(c) = &self.clicker {
            c.stop();
        } else if !self.waiting {
            self.waiting = true;
            self.status = "Waiting for permission...".into();
            self.input.clone().prepare(self.settings.restore_token.clone(), self.notify.clone());
        }
    }

    fn start(&mut self) {
        let n = &self.settings.numbers;
        let ms = |v: i64| Duration::from_millis(v as u64);
        let p = Params {
            interval: ms(n[INTERVAL] * 10),
            delay: ms(n[DELAY] * 100),
            duration: ms(n[DURATION] * 1000),
            hold: ms(n[HOLD]),
            button: self.settings.button,
        };
        self.active = Duration::ZERO;
        self.clicker = Some(Clicker::start(p, self.input.clone(), self.notify.clone()));
    }

    pub fn handle(&mut self, e: Event) {
        match e {
            Event::Status(s) => self.status = s,
            Event::ClickingStarted(t) => self.started = Some(t),
            Event::Finished { status, active } => {
                self.clicker = None;
                self.started = None;
                self.active = active;
                self.status = status;
            }
            Event::HotkeyPressed => self.toggle(),
            Event::HotkeyBound(key) => {
                if !key.eq_ignore_ascii_case(HOTKEYS[self.settings.hotkey]) && !self.running() {
                    self.status = format!("Hotkey set by desktop: {key}");
                }
                self.hotkey_text = key;
            }
            Event::HotkeyFailed(msg) => {
                log::warn(format!("Hotkey: {msg}"));
                if !self.running() {
                    self.status = msg;
                }
            }
            Event::RestoreToken(t) => {
                self.settings.restore_token = t;
                self.save();
            }
            Event::Prepared(result) => {
                self.waiting = false;
                match result {
                    Ok(()) => self.start(),
                    Err(e) => self.status = e,
                }
            }
        }
    }

    /// Stops clicking, releases the mouse button and saves.
    pub fn close(&mut self) {
        self.clicker = None;
        self.input.shutdown();
        self.save();
        log::info("==== AutoClicker closed ====");
    }
}
