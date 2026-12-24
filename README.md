# AutoClicker for Linux (x86_64)

A simple mouse auto clicker for Linux, on Wayland (through the desktop portals) and X11. Start and stop it with a button or a hotkey (F6 by default).

## Requirements

| | AppImage / `install.sh` | Arch package / build from source |
|---|---|---|
| **glibc** | **2.44 or newer** | your system's own version |
| **Processor** | 64-bit Intel/AMD **with AVX2** (x86-64-v3) | any 64-bit Intel/AMD |

Check your PC:

```bash
ldd --version | head -n1
grep -qw avx2 /proc/cpuinfo && echo "AVX2: yes" || echo "AVX2: no"
```

On Wayland your desktop must support the RemoteDesktop and GlobalShortcuts portals. It was developed on KDE Plasma 6. The first time you press Start, your desktop asks for permission to control the mouse.

## Install

Download the files from the [latest release](https://github.com/juliandepaepe/AutoClicker-linux/releases/latest) into the same folder and open a terminal there.

### Any Linux x86_64 that meets the requirements

Needs `AutoClicker-x86_64.AppImage` and `install.sh`. No sudo:

```bash
bash install.sh
```

This adds AutoClicker to your application menu. To remove it: `bash install.sh --uninstall`

### Arch, CachyOS, EndeavourOS, Manjaro

Needs `PKGBUILD` and `install-arch.sh`. It builds a pacman package from the source and asks for your password to install it:

```bash
sudo pacman -S --needed base-devel git
bash install-arch.sh
```

To remove it: `sudo pacman -R autoclicker-linux`

### Run the AppImage without installing

```bash
chmod +x AutoClicker-x86_64.AppImage
./AutoClicker-x86_64.AppImage
```

### Check the downloads (optional)

```bash
sha256sum -c SHA256SUMS --ignore-missing
```

## My glibc is older than 2.44

glibc is the core library of your whole system. Get a newer one **by updating your distribution**. Don't install it by hand from [the source code](https://www.gnu.org/software/libc/) or from another distribution's packages: that can leave your system unable to start. Back up your files before upgrading to a new release.

**Arch and CachyOS**

```bash
sudo pacman -Syu
```

**Fedora**: version 45 has glibc 2.44 ([upgrade guide](https://docs.fedoraproject.org/en-US/quick-docs/upgrading-fedora-offline/))

```bash
sudo dnf upgrade --refresh
sudo dnf system-upgrade download --releasever=45
sudo dnf system-upgrade reboot
```

**Ubuntu**: version 26.10 has glibc 2.44 ([upgrade guide](https://documentation.ubuntu.com/server/how-to/software/upgrade-your-release/)). To move from an LTS release to 26.10, first set `Prompt=normal` in `/etc/update-manager/release-upgrades`.

```bash
sudo apt update && sudo apt full-upgrade
sudo do-release-upgrade
```

**Debian, Linux Mint, older Ubuntu, or no AVX2**: build from source instead.

## Build from source

Install the build packages. Debian/Ubuntu (package names not tested there):

```bash
sudo apt install build-essential cmake ninja-build git qt6-base-dev libx11-dev libxtst-dev
```

Then:

```bash
git clone https://github.com/juliandepaepe/AutoClicker-linux.git
cd AutoClicker-linux
cmake -B build -G Ninja -DCMAKE_BUILD_TYPE=Release
cmake --build build
./build/autoclicker
```

This repository uses SHA-256, so cloning it needs Git 2.29 or newer.

## Licence

[GNU General Public License v3.0](LICENSE)
