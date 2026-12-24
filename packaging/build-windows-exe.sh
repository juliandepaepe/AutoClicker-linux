#!/usr/bin/env bash
# Builds windows/AutoClicker.exe on Linux, with the Mono C# compiler in a container (Docker or Podman, for BUILDING only).
# One file for 32-bit and 64-bit Windows. On Windows itself, use windows/build.bat instead.
set -euo pipefail
cd "$(dirname "$0")/.."
extra=()
if command -v docker >/dev/null; then engine=docker
elif command -v podman >/dev/null; then engine=podman; extra=(--userns=keep-id)
else echo "Install Docker or Podman first (only needed to build the .exe)." >&2; exit 1; fi
"$engine" build -t autoclicker-build-windows packaging/windows
"$engine" run --rm "${extra[@]}" --user "$(id -u):$(id -g)" --network none --security-opt label=disable -v "$PWD/windows:/w" -w /w \
  autoclicker-build-windows mcs -langversion:5 -target:winexe -platform:anycpu -optimize+ -warnaserror \
  -win32icon:autoclicker.ico -out:AutoClicker.exe -r:System.dll -r:System.Drawing.dll -r:System.Windows.Forms.dll AutoClicker.cs
ls -l windows/AutoClicker.exe
