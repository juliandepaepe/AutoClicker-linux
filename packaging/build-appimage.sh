#!/usr/bin/env bash
# Builds AutoClicker-x86_64.AppImage. Needs tools/linuxdeploy-x86_64.AppImage and
# tools/linuxdeploy-plugin-qt-x86_64.AppImage (see BUILD.md for their sha256).
set -euo pipefail
cd "$(dirname "$0")/.."
rm -rf build AppDir
cmake -B build -G Ninja -DCMAKE_BUILD_TYPE=Release -DCMAKE_INSTALL_PREFIX=/usr
cmake --build build
DESTDIR=AppDir cmake --install build
# Filtered copy of the Qt plugin dir without KDE's kimg_* image plugins (see tools/qmake-filtered.sh).
QTPLUG="$PWD/build/qtplugins"
rm -rf "$QTPLUG"
cp -a --reflink=auto "$(/usr/bin/qmake6 -query QT_INSTALL_PLUGINS)" "$QTPLUG"
rm -f "$QTPLUG"/imageformats/kimg_*.so
export QT_PLUGIN_DIR_FILTERED="$QTPLUG"
# NO_STRIP: linuxdeploy bundles an old binutils strip that cannot parse .relr.dyn (used by CachyOS libs).
export NO_STRIP=1 APPIMAGE_EXTRACT_AND_RUN=1 QMAKE="$PWD/tools/qmake-filtered.sh" EXTRA_QT_MODULES="dbus"
export PATH="$PWD/tools:$PATH"
./tools/linuxdeploy-x86_64.AppImage --appdir AppDir --plugin qt \
  -d packaging/io.autoclicker.AutoClicker.desktop -i packaging/autoclicker.svg --output appimage
ls -l ./*.AppImage
