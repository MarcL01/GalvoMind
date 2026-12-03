# GalvoMind

**AI-driven laser show controller.**

A standalone, all-Rust ILDA laser show controller built on the **Waveshare
ESP32-P4-WIFI6-DEV-KIT**:

- **Ether Dream output** over Ethernet: one DAC directly, or many behind a
  switch with **automatic discovery**
- **2" touchscreen** (Slint) for start/stop, preset, brightness and blackout
- **Web design suite** on your Wi-Fi: preset/show editor with live previews,
  read-only for everyone, full control after entering the device password
- **Pixel-exact remote display**: the touchscreen UI mirrored in the browser,
  touchable once unlocked
- **Real-time engine on its own core**: render and streaming pinned to core 1,
  UI/web/Wi-Fi on core 0
- **Audio-reactive AI**: a tiny on-device model turns the onboard mic into
  show control signals
- **LLM show design**: bring your own API key in the browser, or connect
  Claude Desktop / Claude Code through the bundled MCP server

- **Desktop emulator** for development without the board: the real 2" UI,
  the real engine, simulated Ether Dreams with live beam previews

> Status: **skeleton**. Host crates, the emulator and the browser suite build
> and pass tests (including streaming to simulated Ether Dreams); the firmware
> is scaffolded but not yet built against ESP-IDF. See
> [docs/roadmap.md](docs/roadmap.md).

Only the ESP32 firmware may drive real Ether Dreams; desktop builds are
limited to simulated DACs on loopback ([ADR 0005](docs/adr/0005-product-scope-and-emulator.md)).

## Repository layout

```text
crates/
  ether-dream/   no_std Ether Dream protocol codec (sans-IO)
  laser-core/    no_std point pipeline: frames, blanking, colour, safety
  ilda/          no_std ILDA (.ild) format
  show-model/    show/preset JSON model + JSON Schema (also the LLM contract)
  show-engine/   preset -> frame renderer (device + browser preview)
  audio-ai/      audio features + on-device control model
  dac/           LaserOutput trait, discovery, Ether Dream streamer, fake DAC
  engine/        render task + per-DAC streamers (core 1 on the device)
  laser-preview/ beam rasteriser for previews (additive light + glow)
  suite-ui/      Slint design suite (browser via web/, desktop via emulator)
  api-types/     REST/WS types, auth handshake, display-mirror wire format
  ui-device/     Slint UI for the 240x320 touchscreen
firmware/        ESP32-P4 firmware (separate workspace: nightly + ESP-IDF)
web/             suite-ui compiled to WASM for the browser
tools/
  emulator/      desktop device emulator (UI + engine + simulated DACs + suite)
  fake-dac/      stand-alone fake Ether Dream with ASCII preview
  galvomind-mcp/     MCP server for LLM-driven show design
xtask/           local CI and dev tasks (`cargo xtask help`)
.devcontainer/   Linux image with every toolchain, incl. ESP-IDF
docs/            architecture, hardware, security, safety, AI, tooling, ADRs
```

## Quick start (no hardware needed)

```sh
cargo xtask emulator             # device UI + engine + simulated Ether Dreams + design suite
cargo xtask web --serve          # browser suite on http://127.0.0.1:8080 (needs wasm-pack)
cargo xtask ci                   # local CI: fmt, clippy, tests, web size budget, firmware
cargo run -p fake-dac            # pretend to be an Ether Dream on your LAN (for the firmware)
cargo run -p galvomind-mcp -- schema # print the show JSON Schema
```

There is no CI on GitHub: run `cargo xtask ci` before pushing
([tooling](docs/tooling.md)). Firmware: [firmware/README.md](firmware/README.md)
or the dev container.

## Documentation

- [Architecture](docs/architecture.md): cores, networks, pipeline, display mirror
- [Hardware](docs/hardware.md): BOM, wiring, network topologies
- [Security](docs/security.md): read-only by default, password handshake
- [Laser safety](docs/laser-safety.md)
- [Audio AI](docs/ai-audio.md)
- [Web suite & LLM integration](docs/web-suite.md)
- [Tooling, local CI, platforms](docs/tooling.md)
- [Ether Dream protocol notes](docs/ether-dream-protocol.md)
- [Decisions (ADRs)](docs/adr/)

## Safety

Lasers can cause permanent eye injury. This software includes a safety stage,
but it does not replace a hardware interlock, an emergency stop or a proper
installation. See [docs/laser-safety.md](docs/laser-safety.md).

## License

Dual-licensed under MIT or Apache-2.0 at your option (license files to be
added).
