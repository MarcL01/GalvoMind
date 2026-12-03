# Firmware (ESP32-P4)

Rust `std` on ESP-IDF v5.5 ([ADR 0001](../docs/adr/0001-rust-std-on-esp-idf.md)).
Separate Cargo workspace: nightly toolchain, `build-std`, target
`riscv32imafc-esp-espidf`.

> Status: scaffolded, **not yet compiled**. Phase 0 in
> [docs/roadmap.md](../docs/roadmap.md) is getting this to build and run.

## Toolchain

Easiest: the dev container (`.devcontainer/`, see [docs/tooling.md](../docs/tooling.md))
has everything below preinstalled; run `cargo xtask fw build` from the repo
root. Natively:

```sh
cargo install espup ldproxy espflash
espup install            # not strictly needed for RISC-V, but installs helpers
rustup toolchain install nightly --component rust-src
```

ESP-IDF itself is downloaded automatically by `esp-idf-sys` on the first build
(into `firmware/.embuild/`, git-ignored). That first build takes a while.

## Configure

```sh
cp env.example .env      # Wi-Fi + control password (git-ignored)
set -a; . ./.env; set +a
```

## Build and flash

```sh
cargo build --release
cargo run --release      # flashes via espflash and opens the monitor
```

## Layout

| File | Purpose |
|---|---|
| `src/main.rs` | Startup order and core allocation |
| `src/tasks.rs` | `PinnedSpawner`: engine task roles -> core + priority |
| `src/net.rs` | Ethernet (laser LAN, DHCP server) + Wi-Fi via the C6 |
| `src/web.rs` | HTTP/WebSocket routes (table in the module docs) |
| `src/display.rs` | Slint platform, LCD/touch, display mirror |
| `src/audio.rs` | I2S capture -> `audio-ai` -> engine |
| `sdkconfig.defaults` | ESP-IDF settings (PSRAM, lwIP affinity, WS support) |
| `partitions.csv` | 16 MB layout: 2× OTA, web assets, coredump, storage |
