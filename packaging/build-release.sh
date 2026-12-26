#!/usr/bin/env bash
# Builds every Linux and Windows release file into dist/v<version>/. Needs Docker or Podman (for BUILDING only).
# For the AppImage it also needs tools/linuxdeploy-x86_64.AppImage (see BUILD.md). macOS: see build-macos.sh.
set -euo pipefail
cd "$(dirname "$0")/.."
extra=()
if command -v docker >/dev/null; then engine=docker
elif command -v podman >/dev/null; then engine=podman; extra=(--userns=keep-id)
else echo "Install Docker or Podman first (only needed to build)." >&2; exit 1; fi
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n1)
out=dist/v$version
mkdir -p target "$out"
"$engine" build -q -t autoclicker-build-rust packaging >/dev/null
"$engine" run --rm "${extra[@]}" --user "$(id -u):$(id -g)" -e HOME=/tmp --security-opt label=disable -v "$PWD:/src" -w /src \
  autoclicker-build-rust bash packaging/build-in-container.sh

rel() { echo "target/$1/release/autoclicker"; }
install -m 755 "$(rel x86_64-pc-windows-gnu).exe" "$out/AutoClicker.exe"
install -m 755 "$(rel i686-pc-windows-gnu).exe" "$out/AutoClicker-32bit.exe"
work=$(mktemp -d); trap 'rm -rf "$work"' EXIT
for cpu in x86_64 aarch64; do
  t=AutoClicker-linux-$cpu; mkdir "$work/$t"
  install -m 755 "$(rel $cpu-unknown-linux-musl)" "$work/$t/AutoClicker"
  install -m 755 packaging/install.sh "$work/$t/"
  install -m 644 LICENSE THIRD-PARTY-LICENSES.txt "$work/$t/"
  tar -C "$work" -czf "$out/$t.tar.gz" --owner=0 --group=0 --numeric-owner --mode='u=rwX,go=rX' --sort=name "$t"
done

if [ -f tools/linuxdeploy-x86_64.AppImage ]; then
  tool=$PWD/tools/linuxdeploy-x86_64.AppImage
  (cd "$work" && "$tool" --appimage-extract >/dev/null)
  a=$work/AppDir; id=io.autoclicker.AutoClicker
  install -Dm755 "$(rel x86_64-unknown-linux-musl)" "$a/usr/bin/autoclicker"
  install -Dm644 packaging/$id.desktop "$a/usr/share/applications/$id.desktop"
  install -Dm644 packaging/autoclicker.svg "$a/usr/share/icons/hicolor/scalable/apps/autoclicker.svg"
  install -Dm644 -t "$a/usr/share/licenses/autoclicker" LICENSE THIRD-PARTY-LICENSES.txt
  ln -s usr/bin/autoclicker "$a/AppRun"; ln -s usr/share/applications/$id.desktop "$a/$id.desktop"
  ln -s usr/share/icons/hicolor/scalable/apps/autoclicker.svg "$a/autoclicker.svg"; ln -s autoclicker.svg "$a/.DirIcon"
  tool=$(find "$work/squashfs-root" -name appimagetool -path '*bin*' | head -n1)
  ARCH=x86_64 PATH="$(dirname "$tool"):$PATH" "$tool" --no-appstream "$a" "$out/AutoClicker-linux-x86_64.AppImage" >"$work/log" 2>&1 || { cat "$work/log"; exit 1; }
  chmod 755 "$out/AutoClicker-linux-x86_64.AppImage"
else
  echo "tools/linuxdeploy-x86_64.AppImage is missing: no AppImage was made." >&2
fi
install -m 755 packaging/install.sh packaging/arch/install-arch.sh "$out/"
install -m 644 packaging/arch/PKGBUILD THIRD-PARTY-LICENSES.txt "$out/"
cd "$out"
for f in *.exe *.tar.gz *.AppImage; do sha256sum "$f" > "$f.sha256"; done
ls -l
