# Only for building the release files (see build-release.sh), not for running the app.
FROM rust:1-slim-bookworm
RUN apt-get update && apt-get install -y --no-install-recommends gcc-mingw-w64-x86-64 gcc-mingw-w64-i686 lld file \
 && rm -rf /var/lib/apt/lists/*
RUN rustup target add x86_64-unknown-linux-musl aarch64-unknown-linux-musl x86_64-pc-windows-gnu i686-pc-windows-gnu
ENV CARGO_HOME=/src/target/cargo-home
