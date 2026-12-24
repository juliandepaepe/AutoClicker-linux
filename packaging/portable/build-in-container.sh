#!/usr/bin/env bash
# Runs inside the container (see ../build-appimage.sh). /src = project, read-only; /out = result.
set -euo pipefail
work=$(mktemp -d)
cd "$work"
cmake -S /src -B build -G Ninja -DCMAKE_BUILD_TYPE=Release -DCMAKE_INSTALL_PREFIX=/usr
cmake --build build --target autoclicker
DESTDIR="$work/AppDir" cmake --install build
# linuxdeploy leaves this one to the system, but not every desktop has it installed (seen on Ubuntu 24.04).
install -Dm644 "$(realpath /usr/lib/x86_64-linux-gnu/libOpenGL.so.0)" AppDir/usr/lib/libOpenGL.so.0
# Both window systems: Qt picks Wayland or X11 (xcb) when the app starts.
export EXTRA_PLATFORM_PLUGINS="libqwayland-generic.so;libqwayland-egl.so"
export EXTRA_QT_MODULES="dbus;waylandclient;waylandcompositor"
export QMAKE=/usr/bin/qmake6 APPIMAGE_EXTRACT_AND_RUN=1 NO_STRIP=1
export PATH="/src/tools:$PATH"
/src/tools/linuxdeploy-x86_64.AppImage --appdir AppDir --plugin qt \
  -d /src/packaging/io.autoclicker.AutoClicker.desktop -i /src/packaging/autoclicker.svg --output appimage
install -m 755 AutoClicker-x86_64.AppImage /out/
echo "--- bundled plugins"; find AppDir/usr/plugins -type f -printf '%P\n' | sort
echo "--- newest glibc symbol needed"
find AppDir -type f \( -name '*.so*' -o -path '*/usr/bin/*' \) -print0 | { xargs -0 objdump -T 2>/dev/null || true; } | grep -o 'GLIBC_2\.[0-9]*' | sort -uV | tail -n1
echo "--- libraries expected from the system"
find AppDir -type f \( -name '*.so*' -o -path '*/usr/bin/*' \) -print0 | { xargs -0 objdump -p 2>/dev/null || true; } |
  awk '/NEEDED/{print $2}' | sort -u | while read -r l; do [ -e "AppDir/usr/lib/$l" ] || printf '%s ' "$l"; done; echo
echo "--- processor level needed (empty = any x86_64)"
find AppDir -type f \( -name '*.so*' -o -path '*/usr/bin/*' \) -print0 | { xargs -0 readelf -n 2>/dev/null || true; } | grep 'ISA needed' | sort | uniq -c || true
