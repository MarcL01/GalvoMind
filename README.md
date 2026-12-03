# Laser Controller (working title)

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

> Status: **skeleton**. Host-side crates build and pass tests (including
> streaming to a simulated Ether Dream); the firmware is scaffolded but not
> yet built against ESP-IDF. See [docs/roadmap.md](docs/roadmap.md).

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
  api-types/     REST/WS types, auth handshake, display-mirror wire format
  ui-device/     Slint UI for the 240x320 touchscreen
firmware/        ESP32-P4 firmware (separate workspace: nightly + ESP-IDF)
web/             Leptos (WASM) web suite
tools/
  simulator/     device UI + engine on your desktop
  fake-dac/      Ether Dream emulator with ASCII preview
  laser-mcp/     MCP server for LLM-driven show design
docs/            architecture, hardware, security, safety, AI, roadmap, ADRs
```

## Quick start (no hardware needed)

```sh
cargo test                       # all host crates, incl. streaming to a fake Ether Dream
cargo run -p simulator           # the real device UI + engine in a 240x320 window
cargo run -p fake-dac            # pretend to be an Ether Dream on your LAN
cargo run -p laser-mcp -- schema # print the show JSON Schema
```

Web suite (needs `cargo install trunk`):

```sh
cd web && trunk serve
```

Firmware: see [firmware/README.md](firmware/README.md).

## Documentation

- [Architecture](docs/architecture.md): cores, networks, pipeline, display mirror
- [Hardware](docs/hardware.md): BOM, wiring, network topologies
- [Security](docs/security.md): read-only by default, password handshake
- [Laser safety](docs/laser-safety.md)
- [Audio AI](docs/ai-audio.md)
- [Web suite & LLM integration](docs/web-suite.md)
- [Ether Dream protocol notes](docs/ether-dream-protocol.md)
- [Decisions (ADRs)](docs/adr/)

## Safety

Lasers can cause permanent eye injury. This software includes a safety stage,
but it does not replace a hardware interlock, an emergency stop or a proper
installation. See [docs/laser-safety.md](docs/laser-safety.md).

## License

Dual-licensed under MIT or Apache-2.0 at your option (license files to be
added).
