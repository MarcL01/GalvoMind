# ADR 0001: Rust `std` on ESP-IDF for the firmware

**Status:** accepted

## Context

The P4 needs Wi-Fi through the ESP32-C6 (`esp_hosted` / `esp_wifi_remote`),
RMII Ethernet, an HTTP/WebSocket server, LittleFS, OTA and mDNS. Those are
mature ESP-IDF components. The bare-metal `esp-hal` (`no_std`) ecosystem
doesn't cover the hosted Wi-Fi path on the P4.

## Decision

Use `esp-idf-svc` / `esp-idf-hal` (Rust `std` on top of ESP-IDF v5.5,
FreeRTOS SMP). Core pinning goes through `ThreadSpawnConfiguration`. Keep
protocol, pipeline and engine logic in platform-independent crates that also
build on the desktop and in WASM.

## Consequences

- Nightly toolchain + `build-std` for `riscv32imafc-esp-espidf`; the
  firmware lives in its own Cargo workspace.
- Plain `std::net` / `std::thread` code (the `dac` and `engine` crates) runs
  unchanged on the device and the desktop, and is integration-tested against
  a fake DAC in CI.
- A larger binary than `no_std`; fine with 4 MB OTA slots.
