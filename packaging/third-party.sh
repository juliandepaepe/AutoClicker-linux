#!/usr/bin/env bash
# Rewrites THIRD-PARTY-LICENSES.txt from the libraries in Cargo.lock that end up in a release. Run after changing dependencies.
set -euo pipefail
cd "$(dirname "$0")/.."
cargo fetch --locked
{
  echo "AutoClicker is free software under the GNU General Public License v3.0 (see LICENSE)."
  echo "It contains the following software and font, under their own licences."
  for t in x86_64-unknown-linux-musl aarch64-unknown-linux-musl x86_64-pc-windows-gnu i686-pc-windows-gnu; do
    cargo tree --locked -e normal --prefix none --target "$t" -f '{p}|{l}|{r}'
  done | sed 's/ (\*)$//' | grep -v '^autoclicker ' | sort -u | while IFS='|' read -r name licence url; do
    printf '\n%s\n%s\nLicence: %s\n%s\n\n' "================================================================" "$name" "$licence" "$url"
    dir=$(ls -d "${CARGO_HOME:-$HOME/.cargo}"/registry/src/*/"${name/ v/-}")
    # MIT is always one of the choices here; its text holds the copyright notice.
    f=$(find "$dir" -maxdepth 1 -type f -iname '*mit*' | sort | head -n1)
    [ -n "$f" ] || f=$(find "$dir" -maxdepth 1 -type f \( -iname 'licen*' -o -iname 'copying*' \) | sort | head -n1)
    if [ -n "$f" ]; then cat "$f"; else echo "(the package has no licence file)"; fi
  done
  printf '\n%s\n%s\n\n' "================================================================" "Rust standard library: MIT OR Apache-2.0, https://github.com/rust-lang/rust"
  printf '%s\n%s\n\n' "================================================================" "DejaVu Sans font (Linux version only)"
  cat assets/DejaVuSans-LICENSE.txt
} > THIRD-PARTY-LICENSES.txt
