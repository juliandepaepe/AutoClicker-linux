#!/usr/bin/env bash
# Installs AutoClicker for the current user only. No sudo, nothing outside your home folder.
#   bash install.sh               install (keep the AppImage, or the AutoClicker file of the .tar.gz, next to this script)
#   bash install.sh --uninstall   remove it again (your settings are kept)
set -euo pipefail
data=${XDG_DATA_HOME:-$HOME/.local/share}
bin=$HOME/.local/bin/autoclicker                        # from the .tar.gz
app=$HOME/.local/bin/AutoClicker-x86_64.AppImage        # from the AppImage; the same name as in v1, so updates replace it
old=$HOME/.local/lib/AutoClicker                        # where the .tar.gz of v1.1.0 was installed
desktop=$data/applications/io.autoclicker.AutoClicker.desktop
icon=$data/icons/hicolor/scalable/apps/autoclicker.svg

die() { echo "Error: $*" >&2; exit 1; }
refresh() { if command -v update-desktop-database >/dev/null; then update-desktop-database -q "$data/applications" || true; fi; }

[ "$(id -u)" -ne 0 ] || die "run this as your normal user, not with sudo."
case "${1:-}" in
  "") ;;
  --uninstall)
    rm -f "$bin" "$app" "$desktop" "$icon"; rm -rf "$old"; refresh
    echo "AutoClicker is removed. Settings are kept in ${XDG_CONFIG_HOME:-$HOME/.config}/AutoClicker."
    exit 0 ;;
  *) echo "Usage: $0 [--uninstall]" >&2; exit 2 ;;
esac

here=$(cd "$(dirname "$0")" && pwd)
if [ -f "$here/AutoClicker" ]; then src=$here/AutoClicker; to=$bin
elif [ -f "$here/AutoClicker-linux-x86_64.AppImage" ]; then src=$here/AutoClicker-linux-x86_64.AppImage; to=$app
else die "AutoClicker-linux-x86_64.AppImage is missing: download it to the same folder as this script."; fi

mkdir -p "$(dirname "$to")" "$(dirname "$desktop")" "$(dirname "$icon")"
new=$to.new; trap 'rm -f "$new"' EXIT
install -m 755 "$src" "$new"
run="\"$to\""
if [ "$to" = "$app" ] && ! command -v fusermount3 >/dev/null && ! command -v fusermount >/dev/null; then
  run="env APPIMAGE_EXTRACT_AND_RUN=1 $run"     # no FUSE: unpack on each start (slower)
  export APPIMAGE_EXTRACT_AND_RUN=1
fi
"$new" --version >/dev/null || die "this download doesn't run on this PC ($(uname -m)). Choose the file for your processor."
rm -f "$bin" "$app"; rm -rf "$old"             # only one of them stays installed
mv "$new" "$to"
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
