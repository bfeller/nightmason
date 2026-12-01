# Cross linker for the RG35XX binary. The game is Rust; this image only links it
# against the system's libSDL2. Nothing here runs on the handheld.
FROM ubuntu:24.04
ENV DEBIAN_FRONTEND=noninteractive
RUN apt-get update \
 && apt-get install -y --no-install-recommends gcc-aarch64-linux-gnu libc6-dev-arm64-cross ca-certificates wget \
 && wget -O /tmp/sdl.deb http://ports.ubuntu.com/pool/main/libs/libsdl2/libsdl2-2.0-0_2.30.0+dfsg-1ubuntu3.1_arm64.deb \
 && mkdir -p /tmp/sdl /usr/lib/aarch64-linux-gnu /usr/aarch64-linux-gnu/lib \
 && dpkg-deb -x /tmp/sdl.deb /tmp/sdl \
 && cp -a /tmp/sdl/usr/lib/aarch64-linux-gnu/libSDL2*.so* /usr/lib/aarch64-linux-gnu/ \
 && cp -a /tmp/sdl/usr/lib/aarch64-linux-gnu/libSDL2*.so* /usr/aarch64-linux-gnu/lib/ \
 && ln -sfn libSDL2-2.0.so.0 /usr/lib/aarch64-linux-gnu/libSDL2.so \
 && ln -sfn libSDL2-2.0.so.0 /usr/aarch64-linux-gnu/lib/libSDL2.so \
 && rm -rf /tmp/sdl /tmp/sdl.deb /var/lib/apt/lists/*
