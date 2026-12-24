<p align="center">
  <img src="img/banner.svg" alt="AutoClicker" />
</p>

<p align="center">
  <a href="https://github.com/juliandepaepe/AutoClicker-linux/releases"><img alt="GitHub Downloads" src="https://img.shields.io/github/downloads/juliandepaepe/AutoClicker-linux/total?label=GitHub%20Downloads" /></a>
  <a href="https://github.com/juliandepaepe/AutoClicker-linux/issues"><img alt="GitHub Issues" src="https://img.shields.io/github/issues/juliandepaepe/AutoClicker-linux" /></a>
</p>

## What is AutoClicker-Linux?

AutoClicker-Linux is a custom auto clicker made for Linux x86_64. It clicks the mouse for you at the speed you set, on both Wayland (through the desktop portals) and X11. Start and stop it with a button or a hotkey (F6 by default).

<p align="center">
  <img src="img/screenshot.png" alt="AutoClicker on KDE Plasma, with the settings, the Start button and the active time" />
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

**Made for Linux**

- Works on Wayland and X11, and detects which one you use
- On Wayland it clicks only with your permission, and remembers it if your desktop supports that
- Runs without root and without access to your input devices
- One AppImage with Qt included, for any x86_64 processor
- Simple install script without sudo, and a package build for Arch-based systems

**Windows version**

- One small `.exe` for 32-bit and 64-bit Windows, with nothing to install
- The same settings, hotkeys, click counter and active time as on Linux

**Easy to use**

- One small window that stays on top (on Wayland, your desktop decides)
- Saves your settings automatically
- Keeps a small log file, which helps when something goes wrong
- Free and open source (GPL-3.0)

## Requirements

AutoClicker needs very little on both systems:

| | What you need | Already included |
|---|---|---|
| **Linux** | A desktop with glibc 2.35 or newer. No root, no Qt to install | Qt and its plugins are in the download |
| **Windows** | Windows 10 or 11. Nothing to install | Windows itself has the .NET Framework 4 it uses |

### Linux

- **A 64-bit Intel/AMD PC** (x86_64)
- **glibc 2.35 or newer** for the AppImage, for example Ubuntu 22.04, Linux Mint 21, Debian 12 or anything newer, and current Fedora, Arch and CachyOS. Check yours with `ldd --version | head -n1`.
- **Wayland or X11.** The app detects which one you use. You don't need Wayland.

The rest are standard libraries that nearly every Linux desktop already has (X11, Wayland, OpenGL, fontconfig). Docker is not needed to run the app.

### Windows

- **Windows 10 or 11**, 32-bit (x86) or 64-bit (x64)

There is no installer and nothing extra to download. Windows doesn't use desktop portals and doesn't ask for permission: the app clicks and listens for the hotkey through the standard Windows functions (`SendInput` and `RegisterHotKey`).

### Does it work on my Linux desktop?

| Desktop | Clicking | Hotkey |
|---|---|---|
| Any desktop on **X11** | Yes | Yes |
| **KDE Plasma 6** on Wayland (including CachyOS) | Yes | Yes. If F6 does nothing, set it in System Settings > Shortcuts > AutoClicker |
| **GNOME** on Wayland | Should work (not tested) | Needs GNOME 48 or newer (not tested). Otherwise use the button |
| **Sway, Hyprland** and other wlroots-style desktops | No: they don't offer the RemoteDesktop portal | Not useful without clicking |

On Wayland, apps may only click with your permission, so your desktop asks for it the first time you press Start. If your desktop can't do that, log in to an X11 session instead.

### Tested on

**Windows: not tested on a real Windows PC yet.** So far the `.exe` was only tested in Wine on Linux, as a 64-bit and as a 32-bit program: clicking, the hotkey, the timer and stopping all worked there.

**Linux:** The AppImage was started on Ubuntu 22.04, Ubuntu 24.04, Debian 12, Fedora 45 and Arch Linux, in containers, under both X11 and Wayland. Clicking and the hotkey were tested in those containers on X11, and on a real PC running CachyOS with KDE Plasma 6 on Wayland. The `.tar.gz` was tested on Ubuntu 24.04, Debian 12, Fedora 45, Arch Linux and openSUSE Tumbleweed, in containers on X11.

## Install

Download the files from the [latest release](https://github.com/juliandepaepe/AutoClicker-linux/releases/latest) into the same folder and open a terminal there.

The commands below work in **any terminal and shell**: bash, zsh, fish (the CachyOS default) and others. Type them exactly as shown. The word `bash` in front of a script only means that bash runs it, so you don't have to switch shells or use `chmod`. Bash is already installed on nearly every distribution.

### Windows

1. Download `AutoClicker.exe` and put it in a folder of its own, for example in Documents. It keeps `settings.ini` and its log next to itself.
2. Double-click it. That's all.

The file isn't signed, so Windows may show a "Windows protected your PC" message the first time. Click **More info**, then **Run anyway**, if you trust the download.

If clicks don't reach a program that runs as administrator, start AutoClicker as administrator too. To remove AutoClicker, delete the folder.

### Any Linux x86_64 that meets the requirements

Choose the AppImage (one file) or the `.tar.gz` (a normal folder, which doesn't need FUSE). Both contain the same program.

**AppImage:** needs `AutoClicker-x86_64.AppImage` and `install.sh`. No sudo:

```sh
bash install.sh
```

**.tar.gz:** has its own `install.sh` inside:

```sh
tar -xzf AutoClicker-linux-x86_64.tar.gz
cd AutoClicker-linux-x86_64
bash install.sh
```

Both add AutoClicker to your application menu. To remove it: `bash install.sh --uninstall`

To run the `.tar.gz` without installing, start `./AutoClicker` in the unpacked folder.

### Arch, CachyOS, EndeavourOS, Manjaro

Needs `PKGBUILD` and `install-arch.sh`. It builds a pacman package from the source and asks for your password to install it:

```sh
sudo pacman -S --needed base-devel git
bash install-arch.sh
```

To remove it: `sudo pacman -R autoclicker-linux`

### Run the AppImage without installing

```sh
chmod +x AutoClicker-x86_64.AppImage
./AutoClicker-x86_64.AppImage
```

Without a terminal: right-click the file, open **Properties**, allow it to run as a program (the wording differs per desktop), then double-click it.

### Check the download (optional)

Download `AutoClicker-x86_64.AppImage.sha256` to the same folder, then:

```sh
sha256sum -c AutoClicker-x86_64.AppImage.sha256
```

It should say `AutoClicker-x86_64.AppImage: OK`.

## Problems?

Please report them at [github.com/juliandepaepe/AutoClicker-linux/issues](https://github.com/juliandepaepe/AutoClicker-linux/issues). Include:

- your distribution and desktop, and whether you use Wayland or X11 (`echo $XDG_SESSION_TYPE $XDG_CURRENT_DESKTOP`)
- what you did and what happened
- the last lines of the log: `tail -n 30 ~/.local/state/AutoClicker/AutoClicker.log` on Linux, or `AutoClicker.log` next to the `.exe` on Windows

If the app doesn't open at all, start it from a terminal and include the message you see there.

## Build from source

### Windows

On Windows 10 or 11 you need no extra tools: the C# compiler is part of Windows. Download the source, open the `windows` folder and double-click `build.bat`. It creates `AutoClicker.exe` in the same folder.

On Linux, `bash packaging/build-windows-exe.sh` builds the same program with Mono (needs Docker or Podman, for building only).

### Linux

Also the way to go if your glibc is older than 2.35 and your distribution has Qt 6. Don't replace glibc by hand: that can stop your system from starting.

Install the build packages. Debian/Ubuntu (package names not tested there):

```sh
sudo apt install build-essential cmake ninja-build git qt6-base-dev libx11-dev libxtst-dev
```

Then:

```sh
git clone https://github.com/juliandepaepe/AutoClicker-linux.git
cd AutoClicker-linux
cmake -B build -G Ninja -DCMAKE_BUILD_TYPE=Release
cmake --build build
./build/autoclicker
```

To build the AppImage and the `.tar.gz` yourself, run `bash packaging/build-appimage.sh` (needs Docker or Podman, for building only; see [BUILD.md](BUILD.md) for the two tools it uses).

This repository uses SHA-256, so cloning it needs Git 2.29 or newer.

## Licence

[GNU General Public License v3.0](LICENSE)
