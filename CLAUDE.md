# CLAUDE.md — AutoClicker: Linux port (CachyOS, AppImage)

You are porting a working Windows autoclicker to Linux. Target: **CachyOS x86_64** (Arch-based, KDE Plasma 6 on **Wayland** by default). Deliverable: **one self-contained AppImage**.
The Windows original is the behavioral spec: `reference/windows/AutoClicker.cs` (C#/WinForms, ~350 lines). Read it fully before writing code.

---

## 0. Hard rules (read first, never violate)

```
MUST NOT  run sudo / pacman -S / any system-wide install            -> ask the user, show the exact command
MUST NOT  add udev rules, change groups (input/uinput), chmod /dev/*  -> never, even if a backend "needs" it
MUST NOT  create systemd units, autostart entries, cron jobs, shell rc edits
MUST NOT  write outside: this project dir, $XDG_CONFIG_HOME/AutoClicker, $XDG_STATE_HOME/AutoClicker
MUST NOT  read /dev/input/* (keylogging-capable) or use /dev/uinput
MUST NOT  bypass the portal consent dialog or try to auto-accept it
MUST      ask before any network download; downloads go to ./tools/ only; record their sha256 in BUILD.md
MUST      keep clicking stoppable at all times (hotkey AND button AND window close)
MUST      always send button-up after button-down, even when stopping mid-click
```
If a requirement can't be met within these rules, stop and report it. Don't work around it.

---

## 1. Environment facts (check them; don't assume)

Run these read-only checks first and paste the results into `BUILD.md`:
```sh
cat /etc/os-release | grep -E '^(NAME|PRETTY_NAME)='
uname -r
echo "$XDG_SESSION_TYPE $XDG_CURRENT_DESKTOP"
busctl --user introspect org.freedesktop.portal.Desktop /org/freedesktop/portal/desktop \
  | grep -E 'RemoteDesktop|GlobalShortcuts|host.portal.Registry'
busctl --user get-property org.freedesktop.portal.Desktop /org/freedesktop/portal/desktop org.freedesktop.portal.RemoteDesktop version
busctl --user get-property org.freedesktop.portal.Desktop /org/freedesktop/portal/desktop org.freedesktop.portal.GlobalShortcuts version
pacman -Q qt6-base cmake ninja gcc libxtst libx11 fuse2 2>&1
/lib/ld-linux-x86-64.so.2 --help | grep -E 'x86-64-v[234]'   # CPU ISA level support
```
Missing build packages: show the user the following command and **wait for them to run it**:
`sudo pacman -S --needed base-devel cmake ninja qt6-base libx11 libxtst`
(`fuse2` is optional. Without it, run AppImages with `APPIMAGE_EXTRACT_AND_RUN=1`.)

---

## 2. Stack decision (fixed: don't change without asking)

| Concern | Choice | Why |
|---|---|---|
| Language | C++20 | native binary, small, no runtime |
| GUI | Qt 6 Widgets | native on KDE Plasma (CachyOS default), easy AppImage bundling |
| IPC | QtDBus | needed for xdg-desktop-portal |
| Build | CMake + Ninja | |
| Packaging | linuxdeploy + linuxdeploy-plugin-qt → AppImage | standard, bundles Qt + plugins |
| Click (Wayland) | xdg-desktop-portal **RemoteDesktop** | the only unprivileged, sanctioned way |
| Click (X11) | XTest (`libXtst`) | standard on X11 |
| Hotkey (Wayland) | xdg-desktop-portal **GlobalShortcuts** | the only sanctioned way on Wayland |
| Hotkey (X11) | `XGrabKey` on root window | |

Backend choice happens at runtime: `XDG_SESSION_TYPE=wayland` → portal backends; `x11` → X11 backends. Never use XTest under a Wayland session. It only reaches Xwayland clients and behaves differently on each compositor.

---

## 3. Functional spec (must match Windows behavior exactly)

### 3.1 UI: one fixed-size window, always on top, title `AutoClicker`
Rows in this order (label → control):

| # | Label | Control | Range | Step | Decimals | Default | INI key |
|---|---|---|---|---|---|---|---|
| 1 | Click interval (sec): | spinbox | 0.01–3600 | 0.1 | 2 | 1 | `Interval` |
| 2 | Start delay (sec): | spinbox | 0–3600 | 0.1 | 1 | 3 | `Delay` |
| 3 | Active for (sec, 0 = no limit): | spinbox | 0–86400 | 1 | 0 | 0 | `Duration` |
| 4 | Hold button (ms): | spinbox | 0–1000 | 5 | 0 | 30 | `Hold` |
| 5 | Mouse button: | combo | Left, Right, Middle | | | Left (0) | `Button` (index) |
| 6 | Start/Stop hotkey: | combo | F1…F12 | | | F6 (5) | `Hotkey` (index) |

Below the rows: a full-width **Start** button, then a centered status label (initially `Stopped`).
While running: rows 1–3, 5 and 6 are disabled, and the button reads `Stop (F6)` (actual key). Row 4 (Hold) stays enabled, as in the original.
`Qt::WindowStaysOnTopHint` may be ignored on Wayland. That's acceptable; don't hack around it.

### 3.2 Click loop (worker thread: never on the GUI thread)
```
on Start: snapshot all values; disable inputs; spawn worker
worker:
  countdown: every 100 ms set status "Starting in {ceil(left_s)}s..."; abort if stop requested
  status "Clicking..."
  t0 = steady_clock::now()
  wait_ms = max(1, interval_ms - hold_ms)
  if hold_ms >= interval_ms: log WARN "Hold time is not shorter than the interval; effective rate is lower than set."
  loop while running:
    if duration_ms > 0 and elapsed >= duration_ms: break            # reason "duration limit"
    if !backend.down(btn): error = "..."; break                       # reason "error"
    if hold_ms > 0: sleep(hold_ms)                                    # plain sleep, not interruptible
    backend.up(btn)        # ALWAYS, even if stop was requested; log WARN on failure
    clicks++
    every 10 clicks: status "Clicking... {n} clicks"
    every 500 clicks: log INFO
    if stop_cv.wait_for(wait_ms) signaled: break                      # reason "user"
  on exit: re-enable inputs (via queued call to GUI thread); status = error or "Stopped ({n} clicks)"
```
Use `std::condition_variable` + `std::atomic<bool>` for interruptible waits. All GUI updates go through `QMetaObject::invokeMethod(..., Qt::QueuedConnection)`.
Toggle (button or hotkey): running → stop, stopped → start.

### 3.3 Settings
- File: `${XDG_CONFIG_HOME:-~/.config}/AutoClicker/settings.ini`. The AppImage mount is read-only, so never write next to the binary.
- Format: plain `Key=Value` lines, same keys as the table, **invariant culture** (`.` decimal separator whatever the locale). Same file format as Windows, so the files are interchangeable.
- Linux-only extra key: `RestoreToken=` (portal token, see 4.1).
- Load on start, clamp each value to its range, ignore unknown or bad lines. Save on **every** change and on close. If a save fails, show status `Could not save settings` and log WARN.

### 3.4 Log
- File: `${XDG_STATE_HOME:-~/.local/state}/AutoClicker/AutoClicker.log`. When it reaches 512 KiB, rename it to `.log.1` (replacing any old one).
- Line format: `yyyy-MM-dd HH:mm:ss.zzz [LEVEL] [T<thread>] message`, where LEVEL is one of `INFO `, `WARN `, `ERROR`.
- Startup line: distro PRETTY_NAME, kernel, session type, desktop, portal versions, selected click and hotkey backends.
- Log run start (all parameters), first click OK, every 500 clicks, and run end (clicks, seconds, stop reason). Logging must never throw.
- The Windows foreground-window diagnostic has no Wayland equivalent. Log `n/a`.

---

## 4. Platform backends

Interface (keep it this small):
```cpp
struct InputBackend { virtual bool init(QString& err)=0; virtual bool down(int btn)=0; virtual bool up(int btn)=0; virtual ~InputBackend()=default; };
struct HotkeyBackend : QObject { virtual bool bind(int fkeyIndex, QString& err)=0; signals: void activated(); };
// btn: 0=Left 1=Right 2=Middle   fkeyIndex: 0=F1 .. 11=F12
```

### 4.1 Wayland click: `org.freedesktop.portal.RemoteDesktop`
Bus `org.freedesktop.portal.Desktop`, path `/org/freedesktop/portal/desktop`.
Request/Response pattern: every call takes `handle_token` in its options. The result arrives as signal `org.freedesktop.portal.Request.Response(u response, a{sv} results)` on path
`/org/freedesktop/portal/desktop/request/<SENDER>/<TOKEN>`, where SENDER is your unique bus name without the leading `:` and with `.` replaced by `_`. **Subscribe before calling.** response 0 = OK, 1 = user cancelled, 2 = other error.

```
1. CreateSession(a{sv}{handle_token, session_handle_token}) -> results.session_handle (o)
2. SelectDevices(o session, a{sv}{handle_token, types:u=2 /*POINTER*/, persist_mode:u=2, restore_token:s=<saved, if any>})
3. Start(o session, s parent_window="", a{sv}{handle_token}) -> user sees consent dialog (once if token works)
      results: devices (u), restore_token (s)  -> save RestoreToken immediately (tokens are single-use: always store the new one)
4. Per click: NotifyPointerButton(o session, a{sv}{}, i button, u state)   state 1=pressed 0=released
      button = evdev code: Left BTN_LEFT=0x110(272)  Right BTN_RIGHT=0x111(273)  Middle BTN_MIDDLE=0x112(274)
5. On exit: org.freedesktop.portal.Session.Close on the session path.
```
- Initialize lazily the first time Start is pressed (on the GUI thread, async, with the status set to `Waiting for permission...`). If the user cancels, show the status `Permission denied - clicking is not possible` and don't start the worker.
- `persist_mode`/`restore_token` need RemoteDesktop version ≥ 2. Check the `version` property and omit them on v1.
- From the worker thread, send NotifyPointerButton as a fire-and-forget `QDBusMessage` (`QDBusConnection::sessionBus().send(msg)`). Never block on a reply inside the click loop. **VERIFY** on the target that this is thread-safe in the installed Qt version. If it isn't, marshal the calls to a QObject that lives in the worker thread.

### 4.2 Wayland hotkey: `org.freedesktop.portal.GlobalShortcuts`
```
1. CreateSession(a{sv}{handle_token, session_handle_token}) -> session_handle
2. BindShortcuts(o session, a(sa{sv}) [("toggle", {description:"Start/Stop clicking", preferred_trigger:"F6"})], s parent_window="", a{sv}{handle_token})
      results.shortcuts -> read trigger_description; show it if it differs from the requested key
3. Listen: signal Activated(o session_handle, s shortcut_id, t timestamp, a{sv}) -> if shortcut_id=="toggle": emit activated()
```
- If the user changes the F-key in the combo, call BindShortcuts again with the new `preferred_trigger`. The desktop may keep the user's own binding: that's correct, so display what was actually bound.
- If the portal is missing or the call fails, show the status `Global hotkey unavailable - use the button` and log WARN. The app must still work.
- **App identity (VERIFY on target):** portals identify unsandboxed apps by app ID. If `org.freedesktop.host.portal.Registry` exists, call `Register(s app_id="io.autoclicker.AutoClicker", a{sv}{})` **before** any other portal call. KDE may also want a matching `.desktop` file in `~/.local/share/applications/`. **Don't install it automatically.** If it turns out to be needed, ask the user, or suggest an AppImage integration tool they choose themselves (e.g. Gear Lever).

### 4.3 X11 fallbacks
- Click: `XTestFakeButtonEvent(dpy, b, True/False, CurrentTime); XFlush(dpy)` with b = 1 (Left), 3 (Right), 2 (Middle). Use one `Display*` per thread.
- Hotkey: `XGrabKey(root, XKeysymToKeycode(XK_F1+i), mod, ...)` for each of `0, Mod2Mask (NumLock), LockMask, Mod2Mask|LockMask`. Poll events through a `QSocketNotifier` on `ConnectionNumber(dpy)`. `BadAccess` means the key is taken: show `Hotkey Fx is in use by another app`.

---

## 5. Project layout to create
```
CMakeLists.txt
src/main.cpp  MainWindow.{h,cpp}  Clicker.{h,cpp}  Settings.{h,cpp}  Log.{h,cpp}  Diag.{h,cpp}
src/backend/InputBackend.h  PortalInput.{h,cpp}  XTestInput.{h,cpp}
src/backend/HotkeyBackend.h PortalHotkey.{h,cpp} X11Hotkey.{h,cpp}
packaging/io.autoclicker.AutoClicker.desktop   packaging/autoclicker.svg (simple original icon)
packaging/build-appimage.sh
tools/clicktest/   (tiny Qt window that counts clicks per button = safe test target)
reference/windows/AutoClicker.cs   (spec; do not modify)
BUILD.md   (env check output, tool sha256s, build + test results)
```
Compiler flags: `-O2 -march=x86-64 -mtune=generic` (**not** `-march=native`, so the binary runs on any x86_64), plus `-Wall -Wextra`. Link X11/Xtst dynamically. AppImage bundling picks them up, or the host provides them.

## 6. AppImage build
```sh
# tools (ask user first; download into ./tools, chmod +x, record sha256 in BUILD.md)
#   https://github.com/linuxdeploy/linuxdeploy/releases/download/continuous/linuxdeploy-x86_64.AppImage
#   https://github.com/linuxdeploy/linuxdeploy-plugin-qt/releases/download/continuous/linuxdeploy-plugin-qt-x86_64.AppImage
cmake -B build -G Ninja -DCMAKE_BUILD_TYPE=Release -DCMAKE_INSTALL_PREFIX=/usr
cmake --build build && DESTDIR=AppDir cmake --install build
export APPIMAGE_EXTRACT_AND_RUN=1 QMAKE=/usr/bin/qmake6 EXTRA_QT_MODULES="dbus"
./tools/linuxdeploy-x86_64.AppImage --appdir AppDir --plugin qt \
  -d packaging/io.autoclicker.AutoClicker.desktop -i packaging/autoclicker.svg --output appimage
```
**Portability warning (tell the user in your report):** CachyOS repos can ship packages built for x86-64-v3/v4 and always ship the newest glibc. An AppImage built natively on CachyOS therefore **may not run on older CPUs or older distros**. That's fine for "runs on CachyOS". For wider portability, build inside an older distro container (e.g. Ubuntu 22.04 via distrobox or podman). That needs installing a container tool, so ask first.

## 7. Acceptance tests (all must pass; record the results in BUILD.md)
```
[ ] Builds with zero warnings; AppImage starts with a double-click and from a terminal
[ ] First Start shows the portal consent dialog; after accepting and restarting the app, no dialog (restore token works)
[ ] Cancelling consent -> clear status, no crash, app still usable
[ ] clicktest: interval 0.1 s, Duration 5 -> ~50 clicks (±10%), stops by itself, status "Stopped (N clicks)"
[ ] Left / Right / Middle each register as the correct button in clicktest
[ ] Hold 30 ms: clicktest measures press duration of ~30 ms
[ ] Start delay 3 -> countdown 3,2,1 then clicking
[ ] Hotkey toggles start/stop while another window has focus; changing F-key rebinds
[ ] Stop mid-hold: no stuck button (clicktest shows release)
[ ] Settings persist across restarts; German locale (LC_NUMERIC=de_DE.UTF-8) still writes "0.5", not "0,5"
[ ] Corrupt settings.ini -> defaults, no crash
[ ] Closing the window during a run stops clicking within one interval and closes the portal session
[ ] X11 session (if available): XTest + XGrabKey path works
[ ] CPU while clicking at 1 s interval ~0%; RSS < 60 MB
[ ] Log file created, rolls over at 512 KiB, contains the startup diagnostics line
```

## 8. Report back to the user
Plain language: what works, what was verified on real hardware vs. not, the exact path to the `.AppImage`, any command they must run themselves, and known limits (Wayland may ignore always-on-top; the portal dialog appears on first use; portability warning from §6).
