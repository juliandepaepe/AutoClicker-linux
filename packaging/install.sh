#!/usr/bin/env bash
# Installs AutoClicker (the AppImage or the unpacked .tar.gz) for the current user only. No sudo, nothing outside your home folder.
#   bash install.sh               install (keep the AppImage, or the "app" folder of the .tar.gz, next to this script)
#   bash install.sh --uninstall   remove it again (your settings are kept)
set -euo pipefail
MIN_GLIBC=2.35      # newest glibc symbol used by the bundled libraries
data=${XDG_DATA_HOME:-$HOME/.local/share}
app=$HOME/.local/bin/AutoClicker-x86_64.AppImage
appdir=$HOME/.local/lib/AutoClicker      # used by the .tar.gz
desktop=$data/applications/io.autoclicker.AutoClicker.desktop
icon=$data/icons/hicolor/scalable/apps/autoclicker.svg

die() { echo "Error: $*" >&2; exit 1; }
refresh() { if command -v update-desktop-database >/dev/null; then update-desktop-database -q "$data/applications" || true; fi; }

[ "$(id -u)" -ne 0 ] || die "run this as your normal user, not with sudo."
case "${1:-}" in
  "") ;;
  --uninstall)
    rm -f "$app" "$desktop" "$icon"; rm -rf "$appdir"; refresh
    echo "AutoClicker is removed. Settings are kept in ${XDG_CONFIG_HOME:-$HOME/.config}/AutoClicker."
    exit 0 ;;
  *) echo "Usage: $0 [--uninstall]" >&2; exit 2 ;;
esac

[ "$(uname -m)" = x86_64 ] || die "this build is only for 64-bit Intel/AMD (x86_64) PCs."
glibc=$(getconf GNU_LIBC_VERSION 2>/dev/null) || true; glibc=${glibc##* }
[ -n "$glibc" ] || die "this system does not use glibc, which this build needs."
[ "$(printf '%s\n' "$MIN_GLIBC" "$glibc" | sort -V | head -n1)" = "$MIN_GLIBC" ] ||
  die "your system has glibc $glibc, but this build needs $MIN_GLIBC or newer. What to do: https://github.com/juliandepaepe/AutoClicker#build-from-source"

here=$(cd "$(dirname "$0")" && pwd)
src=$here/AutoClicker-linux-x86_64.AppImage
tree=$here/app
[ -x "$tree/usr/bin/autoclicker" ] || [ -f "$src" ] ||
  die "AutoClicker-linux-x86_64.AppImage is missing: download it to the same folder as this script."

mkdir -p "$(dirname "$app")" "$(dirname "$desktop")" "$(dirname "$icon")"
rm -f "$app"; rm -rf "$appdir"             # only one of the two stays installed
if [ -x "$tree/usr/bin/autoclicker" ]; then
  mkdir -p "$(dirname "$appdir")"
  cp -a "$tree" "$appdir"
  run="\"$appdir/usr/bin/autoclicker\""    # plain files: no FUSE needed
else
  install -m 755 "$src" "$app"
  run="\"$app\""
fi
if [ -f "$app" ] && ! command -v fusermount3 >/dev/null && ! command -v fusermount >/dev/null; then
  run="env APPIMAGE_EXTRACT_AND_RUN=1 $run"     # no FUSE: unpack on each start (slower)
fi
# The file name must stay io.autoclicker.AutoClicker.desktop: the Wayland hotkey portal needs it.
cat > "$desktop" <<END
[Desktop Entry]
Type=Application
Name=AutoClicker
Comment=Simple mouse auto clicker
Exec=$run
Icon=autoclicker
Categories=Utility;
Terminal=false
END
cat > "$icon" <<'END'
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64">
  <rect width="64" height="64" rx="14" fill="#2b6cb0"/>
  <circle cx="38" cy="38" r="16" fill="none" stroke="#fff" stroke-width="3" opacity=".5"/>
  <circle cx="38" cy="38" r="9" fill="none" stroke="#fff" stroke-width="3" opacity=".8"/>
  <path d="M14 10 L14 44 L23 36 L29 50 L35 47 L29 33 L41 33 Z" fill="#fff" stroke="#1a365d" stroke-width="2" stroke-linejoin="round"/>
</svg>
END
refresh
echo "AutoClicker is installed. Start it from your application menu."
echo "To remove it: bash install.sh --uninstall"
