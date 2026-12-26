# AutoClicker: build notes

## The code
| File | What it does |
|---|---|
| `src/app.rs`, `clicker.rs`, `settings.rs`, `log.rs` | The app itself, the same on every system |
| `src/linux/` | X11 window (`mod.rs`, `ui.rs`, `canvas.rs`), XTest and key grab (`x11.rs`), Wayland portals (`portal.rs`), D-Bus client (`dbus.rs`) |
| `src/windows.rs` | Win32 window, SendInput, RegisterHotKey |
| `src/macos.rs` | AppKit window, CGEvent, Carbon hotkey |
| `build.rs` | Puts the icon and version into the `.exe` |

Libraries: `x11rb`, `fontdue`, `libc` (Linux), `windows-sys` (Windows), `objc2` + AppKit/Foundation and `libc` (macOS). After changing them, run `packaging/third-party.sh`.

## Release files
`bash packaging/build-release.sh` runs the unit tests and makes everything in `dist/v<version>/` with Docker or Podman. The Linux programs are static (musl), so they run on any distribution. The version number is in `Cargo.toml`; change `packaging/arch/PKGBUILD` and `packaging/windows/autoclicker.manifest` along with it.

The AppImage needs `tools/linuxdeploy-x86_64.AppImage` (for the appimagetool inside it). Without it, only the AppImage is skipped. Checksum in `tools/sha256.txt`.

## Tests of v2.0.0 (2026-12-25)
- [x] 12 unit tests: settings (old files, bad values), click loop (rate, exact time limit, stop during a hold, refused click), D-Bus messages (round trip, damaged input)
- [x] X11 (Xvfb + openbox): typing, lists, hotkey, changing the hotkey, holding the hotkey, hotkey in use, 60 clicks in 3 s received by another window, SIGTERM during a 1 s hold releases the button, 150% scale
- [x] Wayland code against a fake portal: allowed, refused, session closed by the desktop during a run, no hotkey assigned, no portal, no session bus
- [x] Windows .exe in Wine, 64-bit and 32-bit: 60 clicks in 3 s received by another window, stop by hotkey, closing during a 900 ms hold releases the button
- [x] aarch64 in QEMU, X11: the same script as x86_64
- [x] install.sh on Ubuntu 22.04: update from v1.1.0, AppImage and .tar.gz, wrong processor, uninstall
- [ ] KDE Plasma on Wayland on a real PC: permission question, F6, clicks in a game
- [ ] Real Windows 10/11
- [ ] macOS: compiles (type check for Apple silicon only), never linked or run
- [ ] PKGBUILD: needs the tag v2.0.0 on GitHub first
