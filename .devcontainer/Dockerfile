# Linux build environment for everything: host crates, the wasm web suite and
# the ESP32-P4 firmware. Used by VS Code / the devcontainer CLI and by
# `cargo xtask ci --linux` on Windows (docs/tooling.md).
ARG RUST_VERSION=1.100
FROM rust:${RUST_VERSION}-bookworm

ARG USERNAME=dev
ARG USER_UID=1000

# ESP-IDF prerequisites + Slint (fontconfig, xkbcommon, wayland) + espflash (udev).
RUN apt-get update && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
        git wget curl flex bison gperf python3 python3-pip python3-venv cmake ninja-build \
        ccache libffi-dev libssl-dev dfu-util libusb-1.0-0 \
        pkg-config clang libclang-dev \
        libfontconfig1-dev libxkbcommon-dev libwayland-dev libudev-dev \
    && rm -rf /var/lib/apt/lists/*

# Non-root user that owns the toolchains (the base image keeps them in /usr/local).
RUN useradd -m -u ${USER_UID} -s /bin/bash ${USERNAME} \
    && mkdir -p /cargo-target /home/${USERNAME}/.espressif \
    && chown -R ${USERNAME} /usr/local/cargo /usr/local/rustup /cargo-target /home/${USERNAME}/.espressif
USER ${USERNAME}

# Stable (host + wasm32) and nightly + rust-src (firmware build-std).
RUN rustup component add rustfmt clippy \
    && rustup target add wasm32-unknown-unknown \
    && rustup toolchain install nightly --profile minimal --component rust-src,clippy

# Prebuilt tool binaries via cargo-binstall (much faster than cargo install).
RUN curl -L --proto '=https' --tlsv1.2 -sSf \
        https://raw.githubusercontent.com/cargo-bins/cargo-binstall/main/install-from-binstall-release.sh | bash \
    && cargo binstall -y --locked wasm-pack ldproxy espflash

# Keep build output and the ESP-IDF download off the Windows bind mount (slow,
# and target/ must not be shared with Windows builds). xtask gives the
# firmware its own subdirectory so stable and nightly don't thrash each other.
ENV CARGO_TARGET_DIR=/cargo-target \
    ESP_IDF_TOOLS_INSTALL_DIR=global
