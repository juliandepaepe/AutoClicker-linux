<p align="center">
  <img src="img/banner.svg" alt="AutoClicker" />
</p>

<p align="center">
  <a href="https://github.com/juliandepaepe/AutoClicker/releases"><img alt="GitHub Downloads" src="https://img.shields.io/github/downloads/juliandepaepe/AutoClicker/total?label=GitHub%20Downloads" /></a>
  <a href="https://github.com/juliandepaepe/AutoClicker/issues"><img alt="GitHub Issues" src="https://img.shields.io/github/issues/juliandepaepe/AutoClicker" /></a>
</p>

## What is AutoClicker?

AutoClicker is a custom auto clicker for Linux and Windows. It clicks the mouse for you at the speed you set. On Linux it works on both Wayland (through the desktop portals) and X11. Start and stop it with a button or a hotkey (F6 by default).

**Version 2 has been ported to Rust.** The older versions used C++ with Qt on Linux and C# on Windows. The Rust version works the same, but it's much smaller on Linux and needs no Qt or .NET Framework.

<p align="center">
  <img src="img/screenshot.png" alt="AutoClicker while clicking, with the settings, the Stop button and the active time" />
</p>

## Main features

**Clicking**

- Set the time between clicks, from 0.01 seconds to 1 hour
- Choose the mouse button: left, right or middle
- Set how long each click is held down, from 0 to 1000 ms
- Set a start delay of up to 1 hour, with a countdown, so you have time to switch windows
- Click until you stop it, or stop automatically after a set time (up to 24 hours)

**Control**

- Start and stop with a global hotkey, F1 to F12, while another window is in use
- Start and stop with the button in the window
- Live click counter
- Live active time in minutes and seconds and as total seconds, not counting the start delay
- Always releases the mouse button when you stop, even in the middle of a click

**Linux version**

- Works on Wayland and X11, and detects which one you use
- On Wayland it clicks only with your permission, and remembers it if your desktop supports that
- Runs without root and without access to your input devices
- One small program (under 2 MB) that needs no libraries from your system: no Qt, no GTK, any glibc version
- For Intel/AMD (x86_64) and ARM (aarch64) PCs
- Follows the light or dark style of your desktop, and the size setting of large displays

**Windows version**

- One `.exe` of less than 1 MB, with nothing to install
- The same settings, hotkeys, click counter and active time as on Linux

**Easy to use**

- One small window that stays on top (on Wayland, your desktop decides)
- Saves your settings automatically
- Keeps a small log file, which helps when something goes wrong
- Free and open source (GPL-3.0)

## Requirements

| | What you need |
|---|---|
| **Linux** | A 64-bit Intel/AMD or ARM PC with a desktop on X11, or on Wayland with Xwayland |
| **Windows** | Windows 10 or 11. Nothing to install |
| **macOS** | No download yet: the code is there, but it was never run on a Mac. See [Build from source](#build-from-source) |

**Linux:** the program contains everything it needs, so it doesn't matter which distribution or version you have. On Wayland, the window is shown through Xwayland, which nearly every desktop has. Clicking and the hotkey still use the Wayland way (the desktop portals).

**Windows:** the app clicks and listens for the hotkey through the standard Windows functions (`SendInput` and `RegisterHotKey`). There is no permission question.

### Does it work on my Linux desktop?

| Desktop | Clicking | Hotkey |
|---|---|---|
| Any desktop on **X11** | Yes | Yes |
| **KDE Plasma 6** on Wayland (including CachyOS) | Yes | Yes. If F6 does nothing, set it in System Settings > Shortcuts > AutoClicker |
| **GNOME** on Wayland | Should work (not tested) | Needs GNOME 48 or newer (not tested). Otherwise use the button |
| **Sway, Hyprland** and other wlroots-style desktops | No: they don't offer the RemoteDesktop portal | Not useful without clicking |

On Wayland, apps may only click with your permission, so your desktop asks for it the first time you press Start. If your desktop can't do that, log in to an X11 session instead.

### Tested on

Version 2 is a complete rewrite, and **has not been tested on a real PC yet**. So far:

- **Linux, X11:** on a virtual screen in containers (Debian 12 and Ubuntu 22.04): typing, lists, hotkey, clicks received by another window, stopping and closing. The ARM version was tested the same way, in an emulator.
- **Linux, Wayland:** against a simulated desktop portal: permission given, refused and taken away, and the hotkey.
- **Windows:** in Wine, 64-bit and 32-bit: hotkey, clicks received by another window, the time limit, stopping and closing.
- **macOS:** only checked by the compiler.

## Install

Download the files from the [latest release](https://github.com/juliandepaepe/AutoClicker/releases/latest) into the same folder and open a terminal there.

The commands below work in **any terminal and shell**: bash, zsh, fish (the CachyOS default) and others. Type them exactly as shown. The word `bash` in front of a script only means that bash runs it, so you don't have to switch shells or use `chmod`. Bash is already installed on nearly every distribution.

### Windows

1. Download `AutoClicker.exe` and put it in a folder of its own, for example in Documents. It keeps `settings.ini` and its log next to itself.
2. Double-click it. That's all.

Only for a 32-bit Windows: use `AutoClicker-32bit.exe` instead.

The file isn't signed, so Windows may show a "Windows protected your PC" message the first time. Click **More info**, then **Run anyway**, if you trust the download.

If clicks don't reach a program that runs as administrator, start AutoClicker as administrator too. To remove AutoClicker, delete the folder.

Updating from version 1: replace the old `AutoClicker.exe` in the same folder. Your settings are kept.

### Any Linux

Choose the AppImage (one file) or the `.tar.gz` (a normal folder, which doesn't need FUSE). Both contain the same program.

**AppImage** (Intel/AMD only): needs `AutoClicker-linux-x86_64.AppImage` and `install.sh`. No sudo:

```sh
bash install.sh
```

**.tar.gz:** has its own `install.sh` inside. On an ARM PC, use `aarch64` instead of `x86_64`:

```sh
tar -xzf AutoClicker-linux-x86_64.tar.gz
cd AutoClicker-linux-x86_64
bash install.sh
```

Both add AutoClicker to your application menu, and replace version 1 if you installed that with `install.sh`. Your settings are kept. To remove it: `bash install.sh --uninstall`

To run the `.tar.gz` without installing, start `./AutoClicker` in the unpacked folder.

### Arch, CachyOS, EndeavourOS, Manjaro

Needs `PKGBUILD` and `install-arch.sh`. It builds a pacman package from the source and asks for your password to install it:

```sh
sudo pacman -S --needed base-devel git
bash install-arch.sh
```

To remove it: `sudo pacman -R autoclicker`

### Run the AppImage without installing

```sh
chmod +x AutoClicker-linux-x86_64.AppImage
./AutoClicker-linux-x86_64.AppImage
```

Without a terminal: right-click the file, open **Properties**, allow it to run as a program (the wording differs per desktop), then double-click it.

### Check the download (optional)

Download `AutoClicker-linux-x86_64.AppImage.sha256` to the same folder, then:

```sh
sha256sum -c AutoClicker-linux-x86_64.AppImage.sha256
```

It should say `AutoClicker-linux-x86_64.AppImage: OK`.

## Problems?

Please report them at [github.com/juliandepaepe/AutoClicker/issues](https://github.com/juliandepaepe/AutoClicker/issues). Include:

- your distribution and desktop, and whether you use Wayland or X11 (`echo $XDG_SESSION_TYPE $XDG_CURRENT_DESKTOP`)
- what you did and what happened
- the last lines of the log: `tail -n 30 ~/.local/state/AutoClicker/AutoClicker.log` on Linux, or `AutoClicker.log` next to the `.exe` on Windows

If the app doesn't open at all, start it from a terminal and include the message you see there.

## Build from source

You need [Rust](https://rustup.rs) 1.82 or newer. The program uses very few libraries: three on Linux and one on Windows (see [Cargo.toml](Cargo.toml)). `cargo` downloads them.

This repository uses SHA-256, so cloning it needs Git 2.29 or newer. You can also download the source as a zip from the [releases](https://github.com/juliandepaepe/AutoClicker/releases).

```sh
git clone https://github.com/juliandepaepe/AutoClicker.git
cd AutoClicker
cargo build --release
```

- **Linux:** the program is `target/release/autoclicker`.
- **Windows:** the program is `target\release\autoclicker.exe`. Rust asks to install the Visual Studio C++ build tools if you don't have them. Run it from a *Developer Command Prompt*, otherwise the `.exe` gets no icon and an old-fashioned look.
- **macOS** (never tested on a real Mac): `bash packaging/build-macos.sh` makes `AutoClicker.app`. macOS asks you to allow it in System Settings > Privacy & Security > Accessibility.

To build all Linux and Windows release files at once, run `bash packaging/build-release.sh` on Linux (needs Docker or Podman, for building only; see [BUILD.md](BUILD.md)).

## Licence

[GNU General Public License v3.0](LICENSE)

The libraries and the font inside the program have their own licences: see [THIRD-PARTY-LICENSES.txt](THIRD-PARTY-LICENSES.txt).
