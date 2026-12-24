# Build environment for the portable AppImage. Only needed to BUILD it, never to run it.
# Ubuntu 22.04 on purpose: its older glibc and baseline x86-64 packages let the result run on most distributions.
FROM ubuntu:22.04
RUN apt-get update && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
      binutils build-essential ca-certificates cmake desktop-file-utils file libgl1-mesa-dev libx11-dev \
      libxkbcommon-dev libxtst-dev ninja-build patchelf qmake6 qt6-base-dev qt6-base-dev-tools qt6-wayland \
    && rm -rf /var/lib/apt/lists/*
