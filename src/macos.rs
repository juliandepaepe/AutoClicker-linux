//! macOS: an AppKit window, CGEvent for clicking and a Carbon hotkey. macOS asks for the Accessibility permission.
use crate::app::{App, Event, Hotkey, Input, Notify};
use crate::log;
use crate::settings::{Settings, BUTTONS, HOLD, HOTKEYS, NUMBERS};
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, ProtocolObject};
use objc2::{define_class, msg_send, sel, DefinedClass, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::*;
use objc2_foundation::*;
use std::cell::RefCell;
use std::ffi::c_void;
use std::path::PathBuf;
use std::ptr::{null, null_mut};
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Arc, OnceLock};

type Ref = *const c_void;

#[repr(C)]
#[derive(Clone, Copy)]
struct Point {
    x: f64,
    y: f64,
}

#[repr(C)]
struct EventType {
    class: u32,
    kind: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct HotKeyId {
    signature: u32,
    id: u32,
}

type EventHandler = extern "C" fn(Ref, Ref, *mut c_void) -> i32;

#[link(name = "ApplicationServices", kind = "framework")]
extern "C" {
    fn AXIsProcessTrustedWithOptions(options: Ref) -> bool;
    fn CGEventCreate(source: Ref) -> Ref;
    fn CGEventGetLocation(event: Ref) -> Point;
    fn CGEventCreateMouseEvent(source: Ref, kind: u32, position: Point, button: u32) -> Ref;
    fn CGEventPost(tap: u32, event: Ref);
}
#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    fn CFRelease(object: Ref);
}
#[link(name = "Carbon", kind = "framework")]
extern "C" {
    fn GetApplicationEventTarget() -> Ref;
    fn InstallEventHandler(target: Ref, handler: EventHandler, count: usize, types: *const EventType, data: *mut c_void, out: *mut Ref) -> i32;
    fn RegisterEventHotKey(key: u32, modifiers: u32, id: HotKeyId, target: Ref, options: u32, out: *mut Ref) -> i32;
    fn UnregisterEventHotKey(key: Ref) -> i32;
}

const NOT_ALLOWED: &str = "Allow AutoClicker in System Settings > Privacy & Security > Accessibility";
const F_KEYS: [u32; 12] = [0x7a, 0x78, 0x63, 0x76, 0x60, 0x61, 0x62, 0x64, 0x65, 0x6d, 0x67, 0x6f];

pub fn local_time() -> String {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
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

fn trusted(ask: bool) -> bool {
    let options = NSDictionary::from_slices(&[&*NSString::from_str("AXTrustedCheckOptionPrompt")], &[&*NSNumber::new_bool(ask)]);
    // SAFETY: NSDictionary can be used as a CFDictionary.
    unsafe { AXIsProcessTrustedWithOptions(Retained::as_ptr(&options).cast()) }
}

struct Quartz;

impl Input for Quartz {
    fn name(&self) -> &'static str {
        "CGEvent"
    }

    fn prepare(self: Arc<Self>, _: String, notify: Notify) {
        notify(Event::Prepared(if trusted(true) { Ok(()) } else { Err(NOT_ALLOWED.into()) }));
    }

    fn button(&self, button: usize, down: bool) -> Result<(), String> {
        // macOS silently drops clicks without the permission, so check before each press. Always try to release.
        if down && !trusted(false) {
            return Err(NOT_ALLOWED.into());
        }
        let kind = [[2, 1], [4, 3], [26, 25]][button][down as usize]; // kCGEvent...MouseUp and ...MouseDown
        // SAFETY: the created objects are checked and released.
        unsafe {
            let here = CGEventCreate(null());
            if here.is_null() {
                return Err("Could not read the mouse position".into());
            }
            let event = CGEventCreateMouseEvent(null(), kind, CGEventGetLocation(here), button as u32);
            CFRelease(here);
            if event.is_null() {
                return Err("Could not create the click".into());
            }
            CGEventPost(0, event);
            CFRelease(event);
        }
        Ok(())
    }
}

static HOTKEY_NOTIFY: OnceLock<Notify> = OnceLock::new();

extern "C" fn on_hotkey(_: Ref, _: Ref, _: *mut c_void) -> i32 {
    if let Some(n) = HOTKEY_NOTIFY.get() {
        n(Event::HotkeyPressed);
    }
    0
}

struct CarbonHotkey(Ref);

impl CarbonHotkey {
    fn new(notify: Notify) -> Self {
        let _ = HOTKEY_NOTIFY.set(notify);
        let pressed = EventType { class: u32::from_be_bytes(*b"keyb"), kind: 5 }; // kEventHotKeyPressed
        // SAFETY: the handler is a plain function that lives forever.
        unsafe { InstallEventHandler(GetApplicationEventTarget(), on_hotkey, 1, &pressed, null_mut(), null_mut()) };
        CarbonHotkey(null())
    }
}

impl Hotkey for CarbonHotkey {
    fn name(&self) -> &'static str {
        "RegisterEventHotKey"
    }

    fn bind(&mut self, key: usize) -> Result<(), String> {
        let id = HotKeyId { signature: u32::from_be_bytes(*b"ACLK"), id: 1 };
        // SAFETY: self.0 is null or a hotkey that is registered.
        let result = unsafe {
            if !self.0.is_null() {
                UnregisterEventHotKey(self.0);
                self.0 = null();
            }
            RegisterEventHotKey(F_KEYS[key], 0, id, GetApplicationEventTarget(), 0, &mut self.0)
        };
        if result == 0 { Ok(()) } else { Err(format!("Hotkey {} is not available (error {result})", HOTKEYS[key])) }
    }
}

struct State {
    app: App,
    events: Receiver<Event>,
    fields: Vec<Retained<NSTextField>>,
    steppers: Vec<Retained<NSStepper>>,
    lists: [Retained<NSPopUpButton>; 2],
    start: Retained<NSButton>,
    status: Retained<NSTextField>,
    active: Retained<NSTextField>,
}

impl State {
    /// Takes over what was typed. Text that isn't a number brings back the old value.
    fn commit(&mut self) {
        for (i, f) in self.fields.iter().enumerate() {
            if let Some(v) = NUMBERS[i].parse(&f.stringValue().to_string()) {
                self.app.set_number(i, v);
            }
        }
        self.show_numbers();
    }

    fn show_numbers(&self) {
        for (i, v) in self.app.settings.numbers.iter().enumerate() {
            self.fields[i].setStringValue(&NSString::from_str(&NUMBERS[i].show(*v)));
            self.steppers[i].setDoubleValue(*v as f64);
        }
    }

    fn toggle(&mut self) {
        self.commit();
        self.app.toggle();
    }

    fn refresh(&self) {
        let on = !self.app.running();
        for i in (0..NUMBERS.len()).filter(|i| *i != HOLD) {
            self.fields[i].setEnabled(on);
            self.steppers[i].setEnabled(on);
        }
        self.lists.iter().for_each(|l| l.setEnabled(on));
        self.start.setTitle(&NSString::from_str(&self.app.button_text()));
        self.status.setStringValue(&NSString::from_str(&self.app.status));
        self.active.setStringValue(&NSString::from_str(&self.app.active_text()));
    }
}

define_class!(
    // SAFETY: NSObject has no rules for subclasses, and this class has no Drop.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = RefCell<Option<State>>]
    struct Delegate;

    unsafe impl NSObjectProtocol for Delegate {}

    unsafe impl NSApplicationDelegate for Delegate {
        #[unsafe(method(applicationShouldTerminateAfterLastWindowClosed:))]
        fn quit_with_window(&self, _: &NSApplication) -> bool {
            true
        }

        #[unsafe(method(applicationWillTerminate:))]
        fn will_terminate(&self, _: &NSNotification) {
            let state = self.ivars().try_borrow_mut().ok().and_then(|mut s| s.take());
            if let Some(mut s) = state {
                s.commit();
                s.app.close();
            }
        }
    }

    impl Delegate {
        #[unsafe(method(tick:))]
        fn tick(&self, _: &AnyObject) {
            self.with(|s| {
                let mut changed = s.app.running();
                while let Ok(e) = s.events.try_recv() {
                    changed = true;
                    if let Event::HotkeyPressed = e { s.toggle() } else { s.app.handle(e) }
                }
                if changed {
                    s.refresh();
                }
            });
        }

        #[unsafe(method(start:))]
        fn start(&self, _: &AnyObject) {
            self.with(|s| {
                s.toggle();
                s.refresh();
            });
        }

        #[unsafe(method(typed:))]
        fn typed(&self, _: &AnyObject) {
            self.with(State::commit);
        }

        #[unsafe(method(step:))]
        fn step(&self, sender: &NSStepper) {
            let (i, v) = (sender.tag() as usize, sender.doubleValue().round() as i64);
            self.with(|s| {
                s.app.set_number(i, v);
                s.show_numbers();
            });
        }

        #[unsafe(method(choose:))]
        fn choose(&self, sender: &NSPopUpButton) {
            let i = sender.indexOfSelectedItem().max(0) as usize;
            self.with(|s| {
                if sender.tag() == 0 { s.app.set_button(i) } else { s.app.set_hotkey(i) }
                s.refresh();
            });
        }
    }
);

impl Delegate {
    /// Does nothing if AppKit calls back while the state is already in use.
    fn with(&self, f: impl FnOnce(&mut State)) {
        if let Ok(mut s) = self.ivars().try_borrow_mut() {
            if let Some(s) = s.as_mut() {
                f(s);
            }
        }
    }
}

pub fn run() -> Result<(), String> {
    let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join("Library");
    log::init(home.join("Logs/AutoClicker/AutoClicker.log"));
    log::info(format!("==== AutoClicker {} started ====", env!("CARGO_PKG_VERSION")));
    let settings = Settings::load(home.join("Application Support/AutoClicker/settings.ini"));
    let mtm = MainThreadMarker::new().ok_or("not on the main thread")?;
    let process = NSProcessInfo::processInfo();
    log::info(format!("macOS {}, {}, allowed to click: {}", process.operatingSystemVersionString(), std::env::consts::ARCH, trusted(false)));
    // Without this, macOS slows the click loop down when the window is in the background.
    let _activity = process.beginActivityWithOptions_reason(NSActivityOptions::UserInitiatedAllowingIdleSystemSleep, &NSString::from_str("Clicking"));

    let application = NSApplication::sharedApplication(mtm);
    application.setActivationPolicy(NSApplicationActivationPolicy::Regular);
    let delegate = Delegate::alloc(mtm).set_ivars(RefCell::new(None));
    // SAFETY: the normal way to initialise an NSObject.
    let delegate: Retained<Delegate> = unsafe { msg_send![super(delegate), init] };
    application.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));

    const W: f64 = 350.0;
    const H: f64 = 322.0;
    let rect = |x: f64, y: f64, w: f64, h: f64| NSRect::new(NSPoint::new(x, H - y - h), NSSize::new(w, h)); // y counts down
    let style = NSWindowStyleMask::Titled | NSWindowStyleMask::Closable | NSWindowStyleMask::Miniaturizable;
    // SAFETY: a normal window; it is not released on close because Retained owns it.
    let window = unsafe {
        let w = NSWindow::initWithContentRect_styleMask_backing_defer(NSWindow::alloc(mtm), rect(0.0, 0.0, W, H), style, NSBackingStoreType::Buffered, false);
        w.setReleasedWhenClosed(false);
        w
    };
    window.setTitle(&NSString::from_str("AutoClicker"));
    window.setLevel(NSFloatingWindowLevel);
    let view = window.contentView().ok_or("the window has no content")?;
    let target: &AnyObject = &delegate;
    let text = |t: &str, r: NSRect, centered: bool| {
        let l = NSTextField::wrappingLabelWithString(&NSString::from_str(t), mtm);
        l.setFrame(r);
        l.setSelectable(false);
        if centered {
            l.setAlignment(NSTextAlignment::Center);
        }
        view.addSubview(&l);
        l
    };
    let (mut fields, mut steppers) = (Vec::new(), Vec::new());
    for (i, n) in NUMBERS.iter().enumerate() {
        let y = 14.0 + 32.0 * i as f64;
        text(n.label, rect(14.0, y + 3.0, 206.0, 18.0), false);
        let f = NSTextField::textFieldWithString(&NSString::from_str(&n.show(settings.numbers[i])), mtm);
        f.setFrame(rect(222.0, y, 92.0, 23.0));
        let s = NSStepper::new(mtm);
        s.setFrame(rect(317.0, y - 2.0, 19.0, 27.0));
        s.setMinValue(n.min as f64);
        s.setMaxValue(n.max as f64);
        s.setIncrement(n.step as f64);
        s.setValueWraps(false);
        s.setDoubleValue(settings.numbers[i] as f64);
        s.setTag(i as isize);
        // SAFETY: the delegate has these methods and outlives the controls.
        unsafe {
            f.setTarget(Some(target));
            f.setAction(Some(sel!(typed:)));
            s.setTarget(Some(target));
            s.setAction(Some(sel!(step:)));
        }
        view.addSubview(&f);
        view.addSubview(&s);
        fields.push(f);
        steppers.push(s);
    }
    let list = |t: &str, items: &[&str], selected: usize, row: f64, tag: isize| {
        let y = 14.0 + 32.0 * row;
        text(t, rect(14.0, y + 3.0, 206.0, 18.0), false);
        let p = NSPopUpButton::initWithFrame_pullsDown(NSPopUpButton::alloc(mtm), rect(219.0, y - 1.0, 120.0, 26.0), false);
        items.iter().for_each(|i| p.addItemWithTitle(&NSString::from_str(i)));
        p.selectItemAtIndex(selected as isize);
        p.setTag(tag);
        // SAFETY: as above.
        unsafe {
            p.setTarget(Some(target));
            p.setAction(Some(sel!(choose:)));
        }
        view.addSubview(&p);
        p
    };
    let lists = [list("Mouse button:", &BUTTONS, settings.button, 4.0, 0), list("Start/Stop hotkey:", &HOTKEYS, settings.hotkey, 5.0, 1)];
    // SAFETY: as above.
    let start = unsafe { NSButton::buttonWithTitle_target_action(&NSString::from_str("Start"), Some(target), Some(sel!(start:)), mtm) };
    start.setFrame(rect(10.0, 210.0, W - 20.0, 34.0));
    view.addSubview(&start);
    let status = text("", rect(8.0, 250.0, W - 16.0, 34.0), true);
    let active = text("", rect(8.0, 292.0, W - 16.0, 18.0), true);

    let (tx, events) = channel();
    let notify: Notify = Arc::new(move |e| {
        let _ = tx.send(e);
    });
    let app = App::new(settings, Arc::new(Quartz), Box::new(CarbonHotkey::new(notify.clone())), notify);
    let state = State { app, events, fields, steppers, lists, start, status, active };
    state.refresh();
    *delegate.ivars().borrow_mut() = Some(state);

    // SAFETY: the delegate has this method and lives as long as the application.
    let timer = unsafe { NSTimer::timerWithTimeInterval_target_selector_userInfo_repeats(0.05, target, sel!(tick:), None, true) };
    // SAFETY: the common modes keep it running while a menu is open.
    unsafe { NSRunLoop::currentRunLoop().addTimer_forMode(&timer, NSRunLoopCommonModes) };
    window.center();
    window.makeKeyAndOrderFront(None);
    #[allow(deprecated)] // the replacement only exists since macOS 14
    application.activateIgnoringOtherApps(true);
    application.run();
    Ok(())
}
