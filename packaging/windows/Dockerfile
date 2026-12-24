# Build environment for the Windows .exe. Only needed to BUILD it, never to run it.
FROM ubuntu:22.04
RUN apt-get update && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends mono-devel \
    && rm -rf /var/lib/apt/lists/*
