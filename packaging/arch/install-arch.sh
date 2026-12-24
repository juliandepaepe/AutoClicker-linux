#!/usr/bin/env bash
# Builds and installs AutoClicker as a pacman package. Keep PKGBUILD next to this script.
# Remove it later with: sudo pacman -R autoclicker-linux
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
[ "$(id -u)" -ne 0 ] || { echo "Run this as your normal user, not with sudo. It asks for your password itself." >&2; exit 1; }
command -v makepkg >/dev/null || { echo "makepkg not found: this script is only for Arch-based systems. Use install.sh instead." >&2; exit 1; }
[ -f "$here/PKGBUILD" ] || { echo "PKGBUILD is missing: download it to the same folder as this script." >&2; exit 1; }
work=$(mktemp -d); trap 'rm -rf "$work"' EXIT
cp "$here/PKGBUILD" "$work/"
cd "$work"
makepkg --syncdeps --install --needed
