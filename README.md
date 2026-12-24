# AutoClicker for Linux (x86_64)

A simple mouse auto clicker for Linux, on Wayland (through the desktop portals) and X11. Start and stop it with a button or a hotkey (F6 by default).

## Requirements

- **A 64-bit Intel/AMD PC** (x86_64)
- **glibc 2.35 or newer** for the AppImage, for example Ubuntu 22.04, Linux Mint 21, Debian 12 or anything newer, and current Fedora, Arch and CachyOS. Check yours with `ldd --version | head -n1`.
- **Wayland or X11.** The app detects which one you use. You don't need Wayland.

Docker is not needed to run the app.

### Does it work on my desktop?

| Desktop | Clicking | Hotkey |
|---|---|---|
| Any desktop on **X11** | Yes | Yes |
| **KDE Plasma 6** on Wayland (including CachyOS) | Yes | Yes. If F6 does nothing, set it in System Settings > Shortcuts > AutoClicker |
| **GNOME** on Wayland | Should work (not tested) | Needs GNOME 48 or newer (not tested). Otherwise use the button |
| **Sway, Hyprland** and other wlroots-style desktops | No: they don't offer the RemoteDesktop portal | Not useful without clicking |

On Wayland, apps may only click with your permission, so your desktop asks for it the first time you press Start. If your desktop can't do that, log in to an X11 session instead.

### Tested on

The AppImage was started on Ubuntu 22.04, Ubuntu 24.04, Debian 12, Fedora 45 and Arch Linux, in containers, under both X11 and Wayland. Clicking and the hotkey were tested there on X11 only. On a real PC the app is developed on CachyOS with KDE Plasma 6 on Wayland.

## Install

Download the files from the [latest release](https://github.com/juliandepaepe/AutoClicker-linux/releases/latest) into the same folder and open a terminal there.

The commands below work in **any terminal and shell**: bash, zsh, fish (the CachyOS default) and others. Type them exactly as shown. The word `bash` in front of a script only means that bash runs it, so you don't have to switch shells or use `chmod`. Bash is already installed on nearly every distribution.

### Any Linux x86_64 that meets the requirements

Needs `AutoClicker-x86_64.AppImage` and `install.sh`. No sudo:

```sh
bash install.sh
```

This adds AutoClicker to your application menu. To remove it: `bash install.sh --uninstall`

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
- the last lines of the log: `tail -n 30 ~/.local/state/AutoClicker/AutoClicker.log`

If the app doesn't open at all, start it from a terminal and include the message you see there.

## Build from source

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

To build the AppImage yourself, run `bash packaging/build-appimage.sh` (needs Docker or Podman, for building only; see [BUILD.md](BUILD.md) for the two tools it uses).

This repository uses SHA-256, so cloning it needs Git 2.29 or newer.

## Licence

[GNU General Public License v3.0](LICENSE)
