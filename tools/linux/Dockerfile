# Schimmer on Linux, from a Mac or anywhere Docker runs: the gate, and a look at an app under Wayland (Weston,
# nested in a virtual X display). See tools/linux/README.md.
FROM rust:1-bookworm
RUN apt-get update && apt-get install -y --no-install-recommends \
    pkg-config clang cmake libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev libx11-xcb-dev libxcb1-dev \
    libx11-dev libxi-dev libxcursor-dev libxrandr-dev libvulkan-dev libvulkan1 mesa-vulkan-drivers \
    libfontconfig-dev libfreetype-dev libssl-dev libasound2-dev libzstd-dev libgbm-dev libegl-dev \
    xvfb xauth weston xwayland dbus-x11 fonts-dejavu-core imagemagick x11-utils vulkan-tools \
 && rm -rf /var/lib/apt/lists/*
RUN rustup component add clippy rustfmt
WORKDIR /work
