#!/usr/bin/env bash
# Builds AutoClicker-linux-x86_64.AppImage and AutoClicker-linux-x86_64.tar.gz inside an Ubuntu 22.04 container, so it runs on most distributions
# (glibc 2.35 or newer, any x86_64 processor, Wayland and X11).
# Docker or Podman is needed for BUILDING only, not for running the app.
# Also needs tools/linuxdeploy-x86_64.AppImage and tools/linuxdeploy-plugin-qt-x86_64.AppImage (see BUILD.md).
set -euo pipefail
cd "$(dirname "$0")/.."
extra=()
if command -v docker >/dev/null; then engine=docker
elif command -v podman >/dev/null; then engine=podman; extra=(--userns=keep-id)
else echo "Install Docker or Podman first (only needed to build the AppImage)." >&2; exit 1; fi
out=$(mktemp -d); trap 'rm -rf "$out"' EXIT
"$engine" build -t autoclicker-build packaging/portable
"$engine" run --rm "${extra[@]}" --user "$(id -u):$(id -g)" -e HOME=/tmp --security-opt label=disable \
  -v "$PWD:/src:ro" -v "$out:/out" autoclicker-build bash /src/packaging/portable/build-in-container.sh
install -m 755 "$out/AutoClicker-linux-x86_64.AppImage" .
install -m 644 "$out/AutoClicker-linux-x86_64.tar.gz" .
ls -l AutoClicker-linux-x86_64.AppImage AutoClicker-linux-x86_64.tar.gz
