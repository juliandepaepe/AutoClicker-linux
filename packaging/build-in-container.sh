#!/usr/bin/env bash
# Runs inside the container (see build-release.sh): tests, then one build per system.
set -euo pipefail
export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_MUSL_LINKER=rust-lld
cargo test --locked
for target in x86_64-unknown-linux-musl aarch64-unknown-linux-musl x86_64-pc-windows-gnu i686-pc-windows-gnu; do
  cargo build --locked --release --target "$target"
done
