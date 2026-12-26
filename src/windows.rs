//! Windows 10 and 11: a normal Win32 window, SendInput for clicking and RegisterHotKey for the hotkey.
use crate::app::{App, Event, Hotkey, Input, Notify};
use crate::log;
use crate::settings::{Settings, BUTTONS, HOLD, HOTKEYS, NUMBERS};
use std::cell::RefCell;
use std::io::Error;
use std::mem::{size_of, zeroed};
use std::path::PathBuf;
use std::ptr::{null, null_mut};
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;
use windows_sys::w;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::Security::{GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_DWORD, RRF_RT_REG_SZ};
use windows_sys::Win32::System::SystemInformation::GetLocalTime;
use windows_sys::Win32::System::Threading::*;
use windows_sys::Win32::UI::Controls::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const WM_EVENT: u32 = WM_APP;
const HOTKEY_ID: i32 = 1;
const EDIT: usize = 100; // control numbers: 100-103 numbers, 110-113 their arrows
const ARROWS: usize = 110;
const BUTTON: usize = 120;
const HOTKEY: usize = 121;
const START: usize = 122;
const ENTER: usize = 1; // IDOK: what IsDialogMessage makes of the Enter key

const SS_CENTER: u32 = 1;
const SS_NOPREFIX: u32 = 0x80;

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

fn from_wide(s: &[u16]) -> String {
    String::from_utf16_lossy(&s[..s.iter().position(|c| *c == 0).unwrap_or(s.len())])
}

pub fn local_time() -> String {
    // SAFETY: GetLocalTime only fills in the structure.
    let t = unsafe {
        let mut t = zeroed();
        GetLocalTime(&mut t);
        t
    };
    format!("{:04}-{:02}-{:02} {:02}:{:02}:{:02}.{:03}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond, t.wMilliseconds)
}

pub fn show_error(e: &str) {
    // SAFETY: both strings end with a zero and outlive the call.
    unsafe { MessageBoxW(null_mut(), wide(e).as_ptr(), w!("AutoClicker"), MB_ICONERROR) };
}

struct SendInputBackend;

impl Input for SendInputBackend {
    fn name(&self) -> &'static str {
        "SendInput"
    }

    fn prepare(self: Arc<Self>, _: String, notify: Notify) {
        notify(Event::Prepared(Ok(())));
    }

    fn button(&self, button: usize, down: bool) -> Result<(), String> {
        let flags = match (button, down) {
            (0, true) => MOUSEEVENTF_LEFTDOWN,
            (0, false) => MOUSEEVENTF_LEFTUP,
            (1, true) => MOUSEEVENTF_RIGHTDOWN,
            (1, false) => MOUSEEVENTF_RIGHTUP,
            (_, true) => MOUSEEVENTF_MIDDLEDOWN,
            (_, false) => MOUSEEVENTF_MIDDLEUP,
        };
        let mi = MOUSEINPUT { dx: 0, dy: 0, mouseData: 0, dwFlags: flags, time: 0, dwExtraInfo: 0 };
        let input = INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi } };
        // SAFETY: one valid INPUT with its real size.
        if unsafe { SendInput(1, &input, size_of::<INPUT>() as i32) } == 1 {
            return Ok(());
        }
        let code = Error::last_os_error().raw_os_error().unwrap_or(0);
        Err(format!("Windows blocked the click (error {code}). Try running as administrator."))
    }

    /// "program.exe (pid N) 'Window title'"
    fn foreground(&self) -> String {
        // SAFETY: plain queries with buffers of the stated size; the process handle is closed again.
        unsafe {
            let window = GetForegroundWindow();
            if window.is_null() {
                return "(none)".into();
            }
            let (mut pid, mut title) = (0, [0u16; 256]);
            GetWindowThreadProcessId(window, &mut pid);
            GetWindowTextW(window, title.as_mut_ptr(), title.len() as i32);
            let mut path = [0u16; 1024];
            let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if !process.is_null() {
                let mut n = path.len() as u32;
                QueryFullProcessImageNameW(process, 0, path.as_mut_ptr(), &mut n);
                CloseHandle(process);
            }
            let path = from_wide(&path);
            let name = path.rsplit('\\').next().filter(|n| !n.is_empty()).unwrap_or("?");
            format!("{name} (pid {pid}) '{}'", from_wide(&title))
        }
    }
}

struct WindowHotkey(HWND);

impl Hotkey for WindowHotkey {
    fn name(&self) -> &'static str {
        "RegisterHotKey"
    }

    fn bind(&mut self, key: usize) -> Result<(), String> {
        // SAFETY: called on the thread that owns the window.
        unsafe {
            UnregisterHotKey(self.0, HOTKEY_ID);
            if RegisterHotKey(self.0, HOTKEY_ID, MOD_NOREPEAT, VK_F1 as u32 + key as u32) != 0 {
                return Ok(());
            }
        }
        log::warn(format!("RegisterHotKey: {}", Error::last_os_error()));
        Err(format!("Hotkey {} is in use by another app", HOTKEYS[key]))
    }
}

fn registry(name: &str) -> String {
    let (key, name) = (w!("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion"), wide(name));
    // SAFETY: the buffers are as large as stated.
    unsafe {
        let (mut text, mut size) = ([0u16; 128], 256u32);
        if RegGetValueW(HKEY_LOCAL_MACHINE, key, name.as_ptr(), RRF_RT_REG_SZ, null_mut(), text.as_mut_ptr().cast(), &mut size) == 0 {
            return from_wide(&text);
        }
        let (mut number, mut size) = (0u32, 4u32);
        match RegGetValueW(HKEY_LOCAL_MACHINE, key, name.as_ptr(), RRF_RT_REG_DWORD, null_mut(), (&raw mut number).cast(), &mut size) {
            0 => number.to_string(),
            _ => "?".into(),
        }
    }
}

fn system() -> String {
    let (mut name, build) = (registry("ProductName"), registry("CurrentBuild"));
    if build.parse::<u32>().is_ok_and(|b| b >= 22000) {
        name = name.replace("Windows 10", "Windows 11"); // the registry still says 10 on Windows 11
    }
    format!("{name} {} (build {build}.{})", registry("DisplayVersion"), registry("UBR"))
}

fn is_admin() -> bool {
    // SAFETY: the token is closed again and the buffer has the stated size.
    unsafe {
        let mut token = null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return false;
        }
        let (mut e, mut size) = (TOKEN_ELEVATION { TokenIsElevated: 0 }, 0);
        GetTokenInformation(token, TokenElevation, (&raw mut e).cast(), size_of::<TOKEN_ELEVATION>() as u32, &mut size);
        CloseHandle(token);
        e.TokenIsElevated != 0
    }
}

struct Window {
    app: App,
    events: Receiver<Event>,
    window: HWND,
    edits: [HWND; 4],
    lists: [HWND; 2],
    start: HWND,
    status: HWND,
    active: HWND,
    running: bool,
}

thread_local!(static WINDOW: RefCell<Option<Window>> = const { RefCell::new(None) });

fn get_text(h: HWND) -> String {
    let mut t = [0u16; 256];
    // SAFETY: the buffer has the stated size.
    unsafe { GetWindowTextW(h, t.as_mut_ptr(), t.len() as i32) };
    from_wide(&t)
}

/// Only when it changed: setting the same text again flickers.
fn set_text(h: HWND, text: &str) {
    if get_text(h) != text {
        // SAFETY: the string ends with a zero and outlives the call.
        unsafe { SetWindowTextW(h, wide(text).as_ptr()) };
    }
}

impl Window {
    /// Takes over what was typed. Text that isn't a number brings back the old value.
    fn commit(&mut self, i: usize) {
        if let Some(v) = NUMBERS[i].parse(&get_text(self.edits[i])) {
            self.app.set_number(i, v);
        }
        set_text(self.edits[i], &NUMBERS[i].show(self.app.settings.numbers[i]));
    }

    fn commit_all(&mut self) {
        (0..NUMBERS.len()).for_each(|i| self.commit(i));
    }

    fn step(&mut self, i: usize, up: bool) {
        self.commit(i);
        let s = &NUMBERS[i];
        let v = self.app.settings.numbers[i] + if up { s.step } else { -s.step };
        self.app.set_number(i, v.clamp(s.min, s.max));
        set_text(self.edits[i], &s.show(self.app.settings.numbers[i]));
    }

    fn toggle(&mut self) {
        self.commit_all();
        self.app.toggle();
    }

    fn refresh(&mut self) {
        set_text(self.start, &self.app.button_text());
        set_text(self.status, &self.app.status);
        set_text(self.active, &self.app.active_text());
        let running = self.app.running();
        if self.running == running {
            return;
        }
        self.running = running;
        // SAFETY: these windows live as long as the main window.
        unsafe {
            for (i, h) in self.edits.iter().enumerate().filter(|(i, _)| *i != HOLD) {
                EnableWindow(*h, !running as i32);
                EnableWindow(GetDlgItem(self.window, (ARROWS + i) as i32), !running as i32);
            }
            self.lists.iter().for_each(|h| {
                EnableWindow(*h, !running as i32);
            });
            if GetFocus().is_null() && GetForegroundWindow() == self.window {
                SetFocus(self.start); // the focused field was just disabled
            }
            if running {
                SetTimer(self.window, 1, 100, None);
            } else {
                KillTimer(self.window, 1);
            }
        }
    }

    fn command(&mut self, id: usize, code: u32) {
        match id {
            START if code == BN_CLICKED => self.toggle(),
            // SAFETY: GetFocus has no preconditions.
            ENTER if unsafe { GetFocus() } == self.start => self.toggle(),
            ENTER => self.commit_all(),
            BUTTON | HOTKEY if code == CBN_SELCHANGE => {
                // SAFETY: the list is alive.
                let i = unsafe { SendMessageW(self.lists[id - BUTTON], CB_GETCURSEL, 0, 0) };
                if let Ok(i) = usize::try_from(i) {
                    if id == BUTTON { self.app.set_button(i) } else { self.app.set_hotkey(i) }
                }
            }
            EDIT..ARROWS if code == EN_KILLFOCUS => self.commit(id - EDIT),
            _ => {}
        }
    }
}

/// Runs `f` on the window's state. None before and after the window's life, and for messages that Windows sends
/// while the state is already in use (for example the text change that we make ourselves).
fn with<R>(f: impl FnOnce(&mut Window) -> R) -> Option<R> {
    WINDOW.with(|w| w.try_borrow_mut().ok()?.as_mut().map(f))
}

unsafe extern "system" fn procedure(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_EVENT => {
            with(|w| {
                while let Ok(e) = w.events.try_recv() {
                    w.app.handle(e);
                }
                w.refresh();
            });
        }
        WM_TIMER => {
            with(Window::refresh);
        }
        WM_HOTKEY => {
            with(|w| {
                w.toggle();
                w.refresh();
            });
        }
        WM_COMMAND => {
            with(|w| {
                w.command(wp & 0xffff, (wp >> 16) as u32 & 0xffff);
                w.refresh();
            });
        }
        WM_NOTIFY => {
            let n = &*(lp as *const NMUPDOWN);
            if n.hdr.code == UDN_DELTAPOS && (ARROWS..ARROWS + NUMBERS.len()).contains(&n.hdr.idFrom) {
                with(|w| w.step(n.hdr.idFrom - ARROWS, n.iDelta > 0));
                return 1; // the control's own position is not used
            }
        }
        WM_CLOSE => {
            finish();
            DestroyWindow(h);
        }
        WM_ENDSESSION if wp != 0 => finish(),
        WM_DESTROY => PostQuitMessage(0),
        _ => return DefWindowProcW(h, msg, wp, lp),
    }
    0
}

/// Releases the mouse button and saves, once.
fn finish() {
    let window = WINDOW.with(|w| w.try_borrow_mut().ok().and_then(|mut w| w.take()));
    if let Some(mut w) = window {
        w.commit_all();
        w.app.close();
    }
}

pub fn run() -> Result<(), String> {
    let folder = std::env::current_exe().ok().and_then(|p| p.parent().map(PathBuf::from)).unwrap_or_default();
    log::init(folder.join("AutoClicker.log"));
    log::info(format!("==== AutoClicker {} started ====", env!("CARGO_PKG_VERSION")));
    log::info(format!("OS {}, {}, administrator: {}, INPUT size: {} bytes", system(), std::env::consts::ARCH, is_admin(), size_of::<INPUT>()));
    let settings = Settings::load(folder.join("settings.ini"));
    // SAFETY: ordinary window creation. All strings end with a zero; the handles are used on this thread only.
    unsafe { create(settings) }
}

unsafe fn create(settings: Settings) -> Result<(), String> {
    let fail = |what: &str| format!("{what}: {}", Error::last_os_error());
    let instance = GetModuleHandleW(null());
    let classes = INITCOMMONCONTROLSEX { dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32, dwICC: ICC_UPDOWN_CLASS | ICC_STANDARD_CLASSES };
    InitCommonControlsEx(&classes);

    let screen = GetDC(null_mut());
    let dpi = GetDeviceCaps(screen, LOGPIXELSX as i32).max(96);
    ReleaseDC(null_mut(), screen);
    let px = |v: i32| v * dpi / 96;

    let icon = |size| LoadImageW(instance, 1 as *const u16, IMAGE_ICON, GetSystemMetrics(size), GetSystemMetrics(size), 0) as HICON;
    let class = WNDCLASSEXW {
        cbSize: size_of::<WNDCLASSEXW>() as u32,
        style: 0,
        lpfnWndProc: Some(procedure),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: instance,
        hIcon: icon(SM_CXICON),
        hCursor: LoadCursorW(null_mut(), IDC_ARROW),
        hbrBackground: (COLOR_BTNFACE + 1) as usize as HBRUSH,
        lpszMenuName: null(),
        lpszClassName: w!("AutoClickerWindow"),
        hIconSm: icon(SM_CXSMICON),
    };
    if RegisterClassExW(&class) == 0 {
        return Err(fail("RegisterClassEx"));
    }
    let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_CLIPCHILDREN;
    let mut size = RECT { left: 0, top: 0, right: px(300), bottom: px(330) };
    AdjustWindowRectEx(&mut size, style, 0, WS_EX_TOPMOST);
    let (w, h) = (size.right - size.left, size.bottom - size.top);
    let (x, y) = ((GetSystemMetrics(SM_CXSCREEN) - w) / 2, (GetSystemMetrics(SM_CYSCREEN) - h) / 2);
    let window = CreateWindowExW(WS_EX_TOPMOST | WS_EX_CONTROLPARENT, class.lpszClassName, w!("AutoClicker"), style, x, y, w, h, null_mut(), null_mut(), instance, null());
    if window.is_null() {
        return Err(fail("CreateWindowEx"));
    }

    let font = CreateFontW(-px(12), 0, 0, 0, FW_NORMAL as i32, 0, 0, 0, DEFAULT_CHARSET as u32, 0, 0, CLEARTYPE_QUALITY as u32, 0, w!("Segoe UI"));
    let add = |class: *const u16, text: &str, style: u32, ex: u32, id: usize, r: [i32; 4]| {
        let h = CreateWindowExW(ex, class, wide(text).as_ptr(), WS_CHILD | WS_VISIBLE | style, px(r[0]), px(r[1]), px(r[2]), px(r[3]), window, id as HMENU, instance, null());
        SendMessageW(h, WM_SETFONT, font as usize, 0);
        h
    };
    let label = |text: &str, y: i32| add(w!("STATIC"), text, 0, 0, 0, [15, y + 3, 178, 18]);
    let mut y = 15;
    let mut edits = [null_mut(); 4];
    for (i, n) in NUMBERS.iter().enumerate() {
        label(n.label, y);
        edits[i] = add(w!("EDIT"), &n.show(settings.numbers[i]), WS_TABSTOP | ES_AUTOHSCROLL as u32, WS_EX_CLIENTEDGE, EDIT + i, [195, y, 90, 23]);
        SendMessageW(edits[i], EM_SETLIMITTEXT, 9, 0);
        let arrows = add(w!("msctls_updown32"), "", UDS_ALIGNRIGHT | UDS_ARROWKEYS, 0, ARROWS + i, [0, 0, 0, 0]);
        SendMessageW(arrows, UDM_SETBUDDY, edits[i] as usize, 0);
        SendMessageW(arrows, UDM_SETRANGE32, 0, 1000);
        SendMessageW(arrows, UDM_SETPOS32, 0, 500);
        y += 32;
    }
    let mut list = |text: &str, items: &[&str], selected: usize, id: usize| {
        label(text, y);
        let h = add(w!("COMBOBOX"), "", WS_TABSTOP | WS_VSCROLL | CBS_DROPDOWNLIST as u32, 0, id, [195, y, 90, 300]);
        for i in items {
            SendMessageW(h, CB_ADDSTRING, 0, wide(i).as_ptr() as isize);
        }
        SendMessageW(h, CB_SETCURSEL, selected, 0);
        y += 32;
        h
    };
    let lists = [list("Mouse button:", &BUTTONS, settings.button, BUTTON), list("Start/Stop hotkey:", &HOTKEYS, settings.hotkey, HOTKEY)];
    let start = add(w!("BUTTON"), "Start", WS_TABSTOP | BS_PUSHBUTTON as u32, 0, START, [15, 212, 270, 32]);
    // SS_NOPREFIX: a window title or key name may contain "&"
    let status = add(w!("STATIC"), "", SS_CENTER | SS_NOPREFIX, 0, 0, [8, 252, 284, 36]);
    let active = add(w!("STATIC"), "", SS_CENTER, 0, 0, [8, 294, 284, 20]);

    let (tx, events) = channel();
    let target = window as usize; // a handle may be used from any thread for PostMessage
    let notify: Notify = Arc::new(move |e| {
        let _ = tx.send(e);
        PostMessageW(target as HWND, WM_EVENT, 0, 0);
    });
    let app = App::new(settings, Arc::new(SendInputBackend), Box::new(WindowHotkey(window)), notify);
    WINDOW.with(|w| *w.borrow_mut() = Some(Window { app, events, window, edits, lists, start, status, active, running: false }));
    with(Window::refresh);
    ShowWindow(window, SW_SHOWNORMAL);
    SetFocus(start);

    let mut msg = zeroed();
    while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
        if IsDialogMessageW(window, &msg) == 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    finish();
    DeleteObject(font);
    Ok(())
}
