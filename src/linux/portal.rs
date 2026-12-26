//! Wayland: clicking through the RemoteDesktop portal and the hotkey through GlobalShortcuts. The user decides.
use super::dbus::{dict, new_token, s, Bus, Value, DESKTOP};
use crate::app::{Event, Hotkey, Input, Notify};
use crate::log;
use crate::settings::HOTKEYS;
use std::sync::{Arc, Mutex, MutexGuard};

const REMOTE: &str = "org.freedesktop.portal.RemoteDesktop";
const SHORTCUTS: &str = "org.freedesktop.portal.GlobalShortcuts";
const SESSION: &str = "org.freedesktop.portal.Session";
const POINTER: u32 = 2;
const EVDEV: [i32; 3] = [0x110, 0x111, 0x112]; // BTN_LEFT, BTN_RIGHT, BTN_MIDDLE

const DENIED: &str = "Permission denied - clicking is not possible";
const FAILED: &str = "Remote desktop portal error";
const NO_HOTKEY: &str = "Global hotkey unavailable - use the button";

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn session_handle(results: &Value) -> Result<String, String> {
    results.get("session_handle").and_then(Value::as_str).map(String::from).ok_or("the portal gave no session".into())
}

fn close(bus: &Bus, session: &str) {
    let _ = bus.call(session, SESSION, "Close", &[]);
}

pub struct PortalInput {
    bus: Arc<Bus>,
    /// Set only while clicking is allowed.
    session: Arc<Mutex<Option<String>>>,
}

impl PortalInput {
    pub fn new(bus: Arc<Bus>) -> Self {
        let session: Arc<Mutex<Option<String>>> = Arc::default();
        let current = session.clone();
        bus.on_signal(move |m| {
            let mut c = lock(&current);
            let ended = m.member == "ConnectionLost" || (m.interface == SESSION && m.member == "Closed" && c.as_ref() == Some(&m.path));
            if ended && c.take().is_some() {
                log::warn("RemoteDesktop session was closed by the desktop");
            }
        });
        PortalInput { bus, session }
    }

    /// Err((text for the window, text for the log))
    fn open(&self, restore_token: &str, notify: &Notify) -> Result<(), (String, String)> {
        let version = self.bus.version(REMOTE);
        if version == 0 {
            let e = "Remote desktop portal not available".to_string();
            return Err((e.clone(), e));
        }
        let failed = |e: String| (FAILED.to_string(), e);
        let (code, r) = self.bus.request(REMOTE, "CreateSession", |t| vec![dict(vec![("handle_token", s(t)), ("session_handle_token", s(new_token()))])]).map_err(failed)?;
        if code != 0 {
            return Err(failed(format!("CreateSession response {code}")));
        }
        let session = session_handle(&r).map_err(failed)?;
        let path = Value::Path(session.clone());
        let result = (|| {
            // Response 1 = the user said no.
            let check = |step: &str, code: u32| match code {
                0 => Ok(()),
                1 => Err((DENIED.to_string(), format!("{step} was refused"))),
                _ => Err(failed(format!("{step} response {code}"))),
            };
            let (code, _) = self.bus.request(REMOTE, "SelectDevices", |t| {
                let mut o = vec![("handle_token", s(t)), ("types", Value::U32(POINTER))];
                if version >= 2 {
                    o.push(("persist_mode", Value::U32(2)));
                    if !restore_token.is_empty() {
                        o.push(("restore_token", s(restore_token)));
                    }
                }
                vec![path.clone(), dict(o)]
            }).map_err(failed)?;
            check("SelectDevices", code)?;
            let (code, r) = self.bus.request(REMOTE, "Start", |t| vec![path.clone(), s(""), dict(vec![("handle_token", s(t))])]).map_err(failed)?;
            check("Start", code)?;
            // Tokens are single-use: always store the newest one right away.
            let token = r.get("restore_token").and_then(Value::as_str).unwrap_or("");
            if !token.is_empty() {
                notify(Event::RestoreToken(token.into()));
            }
            let devices = r.get("devices").and_then(Value::as_u32).unwrap_or(0);
            if devices & POINTER == 0 {
                return Err((DENIED.to_string(), format!("Portal granted devices={devices}, no pointer")));
            }
            log::info(format!("RemoteDesktop session started (devices={devices}, restore token {})", if token.is_empty() { "none" } else { "saved" }));
            Ok(())
        })();
        match result {
            Ok(()) => *lock(&self.session) = Some(session),
            Err(_) => close(&self.bus, &session),
        }
        result
    }
}

impl Input for PortalInput {
    fn name(&self) -> &'static str {
        "xdg-desktop-portal RemoteDesktop"
    }

    fn prepare(self: Arc<Self>, restore_token: String, notify: Notify) {
        if lock(&self.session).is_some() {
            return notify(Event::Prepared(Ok(())));
        }
        // On its own thread: the user may take a while to answer the permission question.
        std::thread::spawn(move || {
            let result = self.open(&restore_token, &notify).map_err(|(status, details)| {
                log::warn(details);
                status
            });
            notify(Event::Prepared(result));
        });
    }

    fn button(&self, button: usize, down: bool) -> Result<(), String> {
        let session = lock(&self.session).clone().ok_or("The desktop ended the permission to click")?;
        let args = [Value::Path(session), dict(vec![]), Value::I32(EVDEV[button]), Value::U32(down as u32)];
        self.bus.notify(DESKTOP, REMOTE, "NotifyPointerButton", &args).map_err(|e| {
            log::error(e);
            "Could not send the click (the desktop refused it)".into()
        })
    }

    fn shutdown(&self) {
        let session = lock(&self.session).take();
        if let Some(session) = session {
            close(&self.bus, &session);
            log::info("RemoteDesktop session closed");
        }
    }
}

#[derive(Default)]
struct Bound {
    generation: u64,
    session: Option<String>,
}

pub struct PortalHotkey {
    bus: Arc<Bus>,
    notify: Notify,
    bound: Arc<Mutex<Bound>>,
}

impl PortalHotkey {
    pub fn new(bus: Arc<Bus>, notify: Notify) -> Self {
        let bound: Arc<Mutex<Bound>> = Arc::default();
        let (b, n) = (bound.clone(), notify.clone());
        bus.on_signal(move |m| {
            if m.interface == SHORTCUTS && m.member == "Activated" {
                if let [Value::Path(session), Value::Str(id), ..] = &m.body[..] {
                    if id == "toggle" && lock(&b).session.as_ref() == Some(session) {
                        n(Event::HotkeyPressed);
                    }
                }
            }
        });
        PortalHotkey { bus, notify, bound }
    }
}

/// Ok(None) = a newer bind() took over.
fn bind(bus: &Bus, bound: &Mutex<Bound>, generation: u64, key: &str) -> Result<Option<String>, String> {
    let (code, r) = bus.request(SHORTCUTS, "CreateSession", |t| vec![dict(vec![("handle_token", s(t)), ("session_handle_token", s(new_token()))])])?;
    if code != 0 {
        return Err(format!("GlobalShortcuts CreateSession response {code}"));
    }
    let session = session_handle(&r)?;
    let current = {
        let mut b = lock(bound);
        let current = b.generation == generation;
        if current {
            b.session = Some(session.clone());
        }
        current
    };
    if !current {
        close(bus, &session);
        return Ok(None);
    }
    let shortcut = Value::Struct(vec![s("toggle"), dict(vec![("description", s("Start/Stop clicking")), ("preferred_trigger", s(key))])]);
    let (code, r) = bus.request(SHORTCUTS, "BindShortcuts", |t| {
        vec![Value::Path(session), Value::Array("(sa{sv})".into(), vec![shortcut]), s(""), dict(vec![("handle_token", s(t))])]
    })?;
    if code != 0 {
        return Err(format!("BindShortcuts response {code}"));
    }
    let desc = r.get("shortcuts").map(Value::items).unwrap_or_default().iter()
        .find(|x| x.items().first().and_then(Value::as_str) == Some("toggle"))
        .and_then(|x| x.items().get(1)?.get("trigger_description")?.as_str())
        .unwrap_or("").to_string();
    log::info(format!("Global hotkey bound: requested {key}, desktop reports '{desc}'"));
    Ok((lock(bound).generation == generation).then_some(desc))
}

impl Hotkey for PortalHotkey {
    fn name(&self) -> &'static str {
        "xdg-desktop-portal GlobalShortcuts"
    }

    fn bind(&mut self, key: usize) -> Result<(), String> {
        if self.bus.version(SHORTCUTS) == 0 {
            return Err(NO_HOTKEY.into());
        }
        // A session can only bind once, so another key means a fresh session.
        let (generation, old) = {
            let mut b = lock(&self.bound);
            b.generation += 1;
            (b.generation, b.session.take())
        };
        let (bus, notify, bound) = (self.bus.clone(), self.notify.clone(), self.bound.clone());
        std::thread::spawn(move || {
            if let Some(old) = old {
                close(&bus, &old);
            }
            match bind(&bus, &bound, generation, HOTKEYS[key]) {
                Ok(None) => {}
                // KDE registers the action but leaves it unassigned until the user confirms a key.
                Ok(Some(d)) if d.is_empty() => notify(Event::HotkeyFailed("No hotkey assigned: see System Settings > Shortcuts".into())),
                Ok(Some(d)) => notify(Event::HotkeyBound(d)),
                Err(e) => {
                    log::warn(e);
                    if lock(&bound).generation == generation {
                        notify(Event::HotkeyFailed(NO_HOTKEY.into()));
                    }
                }
            }
        });
        Ok(())
    }
}

/// Wayland without a session bus: the window still opens and says what is missing.
pub struct NoPortal;

impl Input for NoPortal {
    fn name(&self) -> &'static str {
        "nothing"
    }
    fn prepare(self: Arc<Self>, _: String, notify: Notify) {
        notify(Event::Prepared(Err("Remote desktop portal not available".into())));
    }
    fn button(&self, _: usize, _: bool) -> Result<(), String> {
        Err("Remote desktop portal not available".into())
    }
}

impl Hotkey for NoPortal {
    fn name(&self) -> &'static str {
        "nothing"
    }
    fn bind(&mut self, _: usize) -> Result<(), String> {
        Err(NO_HOTKEY.into())
    }
}

/// Programs outside a sandbox must tell the portals who they are, before any other portal call on the connection.
pub fn register(bus: &Bus, app_id: &str) {
    match bus.call(DESKTOP, "org.freedesktop.host.portal.Registry", "Register", &[s(app_id), dict(vec![])]) {
        Ok(_) => log::info("Portal app ID registered"),
        Err(e) => log::warn(format!("Portal app ID registration failed: {e}")),
    }
}

pub fn versions(bus: &Bus) -> String {
    format!("RemoteDesktop v{}, GlobalShortcuts v{}", bus.version(REMOTE), bus.version(SHORTCUTS))
}

pub fn prefers_dark(bus: &Bus) -> bool {
    bus.call(DESKTOP, "org.freedesktop.portal.Settings", "Read", &[s("org.freedesktop.appearance"), s("color-scheme")])
        .ok().and_then(|b| b.first().and_then(Value::as_u32)) == Some(1)
}
