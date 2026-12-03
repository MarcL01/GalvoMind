# Roadmap

Each phase ends with something you can demo.

## Done in the skeleton

- [x] Host crates with tests, including streaming to simulated Ether Dreams and reconnect after unplug
- [x] ESP32-only DAC output policy (ADR 0005)
- [x] Desktop emulator: 2" UI, engine, simulated DACs with beam previews, suite with device mirror
- [x] Slint design suite skeleton, native and WASM; laser preview rasteriser
- [x] `cargo xtask` local CI, dev container (ADR 0006)

## Phase 0: bring-up (de-risk the hardware)

- [ ] Run `cargo xtask ci --linux` in the dev container (needs Docker Desktop + WSL2)

- [ ] Install the ESP Rust toolchain (`espup`, `ldproxy`, `espflash`); `firmware` builds for `riscv32imafc-esp-espidf` with ESP-IDF v5.5.x
- [ ] Hello world + logging over USB-C UART; confirm PSRAM (32 MB) and flash (16 MB)
- [ ] Ethernet up (RMII PHY from schematic), static IP, DHCP server on the laser LAN
- [ ] Discover a real Ether Dream and stream a circle (`engine` + `dac`, already tested against the fake DAC)
- [ ] Wi-Fi station via ESP32-C6 (`esp_wifi_remote` + `esp_hosted`); pin component versions and commit `dependencies.lock`
- [ ] Verify the Ether Dream flag bits and underflow behaviour (docs/ether-dream-protocol.md)

**Demo:** a circle on the wall, streamed from the P4 over Ethernet.

## Phase 1: device loop

- [ ] ST7789 + CST816D drivers, Slint `ui-device` on the real screen, backlight PWM
- [ ] HTTP server: static assets, `/api/status`, `/ws` status push
- [ ] Auth handshake (HMAC with `hmac` + `sha2` in `api-types`), session tokens, rate limit
- [ ] Display mirror over WebSocket + touch injection
- [ ] Instrumentation: underflows, buffer-fullness histogram, per-task CPU, shown on dashboard
- [ ] Profile core 1 with 4 DACs at 30 kpps while hammering the web UI

**Demo:** start/stop from the touchscreen *and* from a phone mirror of it.

## Phase 2: persistence and settings

- [ ] LittleFS on `storage`: presets and shows as `show-model` JSON
- [ ] NVS settings (Wi-Fi, password hash, network mode, projector geometry, safety zones)
- [ ] OTA update from the web UI (two app slots); web assets update the `www` partition
- [ ] mDNS `galvomind.local`; AP fallback for first-time Wi-Fi setup
- [ ] Per-projector settings: geometry, colour calibration, safety profile

## Phase 3: design suite

- [ ] Emulator serves the device HTTP/WebSocket API so the browser suite can run against it
- [ ] Suite: WebSocket client, unlock flow, file import bridge (web-sys)
- [ ] Preset editor: layers, generators, colours, modulation matrix, live preview
- [ ] Show timeline (beats/seconds), playlists, transitions
- [ ] ILDA import/export (`ilda` crate in WASM); text generator (single-stroke font)
- [ ] Path optimisation (ordering, angle-aware dwell) in `laser-core`

## Phase 4: audio and AI

- [ ] I2S capture from the onboard mic/codec; optional external line-in ADC
- [ ] FFT features, tempo + beat-phase PLL
- [ ] `tools/model-train` (burn): data pipeline, training, export; on-device inference in `audio-ai`
- [ ] Audio-reactive presets and AI-driven cue changes

## Phase 5: LLM integration

- [ ] Browser assistant (user's API key, structured outputs against the `show-model` schema)
- [ ] `galvomind-mcp` with `rmcp`: tools in docs/web-suite.md, local PNG previews

## Later

- IDN (ILDA Digital Network) and other network DACs behind `LaserOutput`
- Multi-projector mapping (one show spread across projectors)
- OSC / MIDI / Art-Net input for external control
- Timecode sync

## Risks and mitigations

| Risk | Mitigation |
|---|---|
| Rust + ESP-IDF on the P4 is newer than on the S3/C3 | Phase 0 first; `esp-idf-sys` 0.39 lists esp32p4; C components can be called via bindings if a Rust wrapper is missing |
| esp_hosted host/slave version mismatch | Pin component versions; document reflashing the C6 |
| One lwIP thread for both networks | Measure in phase 1; options: lower web priority, cap WS throughput, move tcpip affinity |
| Slint memory/CPU on the device | Software renderer + dirty regions; framebuffer in PSRAM; fonts pre-rendered at build time |
| Web assets outgrow 2 MiB (Slint WASM is ~1.65 MiB gzipped today) | Budget enforced by `xtask ci`; `wasm-opt -Oz`, trim features, enlarge `www` or serve from microSD |
| Slint canvas UI weak at text entry / accessibility in browsers | Thin DOM helpers for file pickers and long text; revisit per ADR 0002 |
