# AutoClicker Linux port: build notes

## Environment (2026-12-13)
- CachyOS, kernel 6.18.67-1-cachyos-lts, KDE Plasma 6.8.4 on Wayland (kwin_wayland + Xwayland)
- Portals: RemoteDesktop v2, GlobalShortcuts v2, host.portal.Registry present
- qt6-base 6.12.1, cmake 4.5.1, ninja 1.13.2, gcc 16.2.1, libxtst 1.2.6, libx11 1.8.14, fuse2 2.9.9
- CPU ISA: x86-64-v4 supported (binary built with -march=x86-64 for portability)

## Tools (downloaded into tools/)
```
cfc1055b2b9dbc08412b579f20990b7b41a17b61beaa5847dc9477c96c9e9617  linuxdeploy-plugin-qt-x86_64.AppImage
36afdc02a991409fc418c110ecc23b1d0e89b792b437551d64a165c585efb0a1  linuxdeploy-x86_64.AppImage
```

## Build
- Native: `cmake -B build -G Ninja -DCMAKE_BUILD_TYPE=Release && cmake --build build`: OK, zero warnings (-Wall -Wextra)
- Windows: `bash packaging/build-windows-exe.sh` (Mono `mcs` in an Ubuntu 22.04 container), or `windows\build.bat` on Windows (the `csc.exe` of .NET Framework 4, so keep the source C# 5). AnyCPU: one file for x86 and x64
- AppImage + .tar.gz: `bash packaging/build-appimage.sh` builds in an Ubuntu 22.04 container (Docker/Podman, build only). Result: glibc 2.35, x86-64 baseline, Wayland + X11 plugins, bundled libOpenGL.so.0

## Tests
- [x] Corrupt settings.ini -> defaults/clamped values, no crash (Delay=99999 -> 3600, Hotkey=42 -> F6, garbage lines ignored)
- [x] German locale (LC_ALL=de_DE.UTF-8) writes "Interval=0.5", round-trips RestoreToken
- [x] Startup diagnostics line in the log (X11 headless run)
- [ ] Portal consent dialog / restore token / hotkey / click counts with tools/clicktest: need the user at the desktop
- [x] 2026-12-24 AppImage in containers (Ubuntu 22.04/24.04, Debian 12, Fedora 45, Arch), X11 (Xvfb): window, F6 hotkey, 20 clicks in 2 s; another window received 20 presses + 20 releases (checked on Ubuntu and Debian)
- [x] 2026-12-24 same containers, Wayland (headless Weston, no portal): native Wayland window, no crash, falls back to "use the button"
- [x] 2026-12-24 v1.0.1 AppImage in an Ubuntu 22.04 container, X11 (Xvfb): active time matches the log (62.6 s -> 1 min 2 sec, 5 s limit -> 0 min 5 sec, stop during the start delay -> 0 min 0 sec)
- [x] 2026-12-24 v1.1.0 AutoClicker.exe in Wine (Arch container, wine-mono), 64-bit and 32-bit: F6 hotkey, a second window received exactly the logged clicks (25 in 5 s, 311 in 62.3 s), hold 30 ms, active time matches the log, closing during a 900 ms hold releases the button
- [ ] AutoClicker.exe and build.bat on real Windows: not tested yet
- [x] 2026-12-24 v1.1.0 .tar.gz in containers (Ubuntu 24.04, Debian 12, Fedora 45, Arch, openSUSE Tumbleweed), X11 (Xvfb): run unpacked, install, run installed, uninstall; F6 hotkey, 30 clicks in 3 s
