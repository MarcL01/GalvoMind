# Architecture

## System overview

```text
                    Your LAN (Wi-Fi)                                   Laser network (Ethernet)
  ┌──────────────┐                    ┌───────────────────────────────┐          ┌──────────────┐
  │ Browser      │  HTTP + WebSocket  │ ESP32-P4  (Waveshare dev kit) │  TCP/UDP │ Ether Dream  │──► ILDA projector
  │  web suite   │◄──────────────────►│                               │◄────────►│ Ether Dream  │──► ILDA projector
  │  (Slint/     │                    │ core 0: Wi-Fi, web, Slint UI  │  switch  │ (IDN later)  │
  │   WASM)      │                    │ core 1: laser engine, audio   │  or      └──────────────┘
  └──────┬───────┘                    │                               │  direct
         │ optional                   │  ESP32-C6 ── SDIO ── Wi-Fi 6  │
  ┌──────▼───────┐                    │  2" ST7789 + CST816D touch    │
  │ LLM (Claude) │                    │  onboard mic ── I2S codec     │
  │ via API key  │                    └───────────────────────────────┘
  │ or galvomind-mcp │
  └──────────────┘
```

**Guiding principle: the browser is the workstation, the ESP32 is the player.**
Editing, previews, ILDA conversion and LLM calls run in the browser (or on
your PC via `galvomind-mcp`). The device stores shows, renders them in real time
and streams points. This keeps the firmware small and its timing predictable.

## Two networks

| Interface | Role | Why |
|---|---|---|
| **Ethernet (RJ45, 100 Mbit)** | Laser network: Ether Dreams, directly or through a dumb switch | Wired, low jitter, isolated from guest Wi-Fi traffic. The P4 runs a **DHCP server** here so DACs get addresses with no router. |
| **Wi-Fi 6 (via the onboard ESP32-C6)** | Control network: web suite, MCP | Joins your existing LAN so phones and laptops can reach `http://galvomind.local`. |

Discovery is passive: every Ether Dream broadcasts a 36-byte status packet on
UDP 7654 once a second, and the engine starts a streamer for each new MAC it
sees. One DAC or ten works the same way.

## Core allocation

The P4 has two 400 MHz RISC-V HP cores (plus an LP core we don't use yet).
FreeRTOS SMP with tasks pinned via `ThreadSpawnConfiguration`
(`firmware/src/tasks.rs`).

| Core | Task | Priority | Notes |
|---|---|---|---|
| 0 | Wi-Fi / esp_hosted | (IDF) | SDIO link to the C6 |
| 0 | HTTP + WebSocket server | medium | per-client bounded queues; never blocks the UI |
| 0 | Slint UI (main task) | low | software renderer into a PSRAM framebuffer |
| 1 | lwIP tcpip | 18 (IDF) | **shared by both interfaces**; pinned to core 1 (revisit after profiling) |
| 1 | DAC streamer ×N | 17 | one per DAC, keeps the buffer at the latency target |
| 1 | Render | 15 | 60 fps, show state, safety stage |
| 1 | Audio + model | 10 | 16 kHz I2S, ~60 inferences/s |
| 1 | Discovery | 5 | UDP 7654 listener |

"Lag-free" in practice means:

1. **Buffer at a latency target, not as full as possible.** Each streamer keeps
   ~30 ms of points queued (900 points at 30 kpps). That absorbs scheduling
   jitter without making audio-reactive content feel late.
2. **The renderer never blocks streamers.** Frames go through a single-slot
   mailbox (`engine::FrameMailbox`). A streamer swaps frames only at loop
   boundaries (no tearing) and repeats the current frame if the renderer is late.
3. **Bounded work on core 0 can't starve core 1.** Web traffic is rate-limited
   and the mirror drops frames instead of queueing them.

Phase 1 adds instrumentation (underflow counters, buffer-fullness histogram,
task CPU usage) shown on the dashboard, so the numbers above get measured
rather than assumed.

## Point pipeline

```text
show-model Preset ─► show-engine::render ─► laser-core Frame (paths)
   ─► blanking::join (dwell, blanked travel) ─► ColorCalibration ─► safety::apply ─► FrameMailbox
   ─► streamer ─► dac::to_ether_dream ─► ether-dream codec ─► TCP 7765
```

`laser-core`, `show-model` and `show-engine` are platform-independent and also
compile to WASM. **The editor preview runs the exact code the projector runs.**

## Crate map

| Crate | Runs on | Purpose |
|---|---|---|
| `crates/ether-dream` | all (`no_std`) | Sans-IO Ether Dream protocol codec + buffer estimator |
| `crates/laser-core` | all (`no_std`) | Points, frames, transforms, blanking, colour, safety |
| `crates/ilda` | all (`no_std`) | `.ild` file format |
| `crates/show-model` | all | Versioned show/preset JSON model + JSON Schema (for LLMs) |
| `crates/show-engine` | all | Preset -> frame renderer |
| `crates/audio-ai` | all (`no_std`) | Audio features + control model |
| `crates/dac` | device, desktop | `LaserOutput` trait, discovery, Ether Dream streamer, fake DAC |
| `crates/engine` | device, desktop | Render task, per-DAC streamers, discovery; platform-agnostic `Spawner` |
| `crates/api-types` | device, browser | REST/WS messages, auth handshake, display-mirror wire format |
| `crates/ui-device` | device, desktop | Slint UI for the 2" screen |
| `crates/laser-preview` | desktop, browser | Beam rasteriser for previews (additive light + glow) |
| `crates/suite-ui` | desktop, browser | Slint design suite, shared by `web/` and the emulator |
| `firmware/` | ESP32-P4 | Wiring: Wi-Fi, Ethernet, HTTP, LCD/touch, audio, task pinning |
| `web/` | browser | `suite-ui` compiled to WASM |
| `tools/emulator` | desktop | Device emulator: 2" UI, engine, simulated Ether Dreams with previews, suite |
| `tools/fake-dac` | desktop | Stand-alone fake Ether Dream (for testing the firmware) |
| `xtask/` | desktop | Local CI and dev tasks ([tooling.md](tooling.md)) |
| `tools/galvomind-mcp` | desktop | MCP server for LLM-driven show design |

## The 2" display and its web mirror

The touchscreen UI is one Slint component (`crates/ui-device/ui/device.slint`)
driven by a small `UiModel` / `UiAction` interface. The firmware uses a custom
Slint `Platform` with a `MinimalSoftwareWindow`:

1. Slint renders into a 240×320 RGB565 framebuffer in PSRAM (`ReusedBuffer`,
   so each frame yields a **dirty region**).
2. The dirty rectangle is sent to the ST7789 over SPI **and** encoded
   (`api_types::display`, raw or RLE) for each browser subscribed on `/ws`.
3. Clicks and drags on the browser canvas come back as `DisplayTouch`
   commands and are dispatched into the **same** Slint window as physical
   touches.

The browser therefore shows the real device UI pixel for pixel, rather than a
re-implementation that could drift. It's a standalone page (`/display`,
`?embed=1` for iframes) that the dashboard embeds. Viewing is public; touch
injection needs the password. See [ADR 0003](adr/0003-display-mirror-pixel-streaming.md).

## Storage

16 MB flash (`firmware/partitions.csv`): two 4 MB OTA slots, 2 MB `www` for
pre-gzipped web assets, 64 KB coredump, ~5.8 MB `storage` (LittleFS) for
presets, shows and ILDA clips. A microSD card (on the board, or the slot on the
display module) can hold large ILDA libraries later.

## Web suite

See [web-suite.md](web-suite.md). In short: Slint compiled to WASM, served
from flash, talking to `/api` and `/ws`, read-only until unlocked with the
device password ([security.md](security.md)).

## Who may drive lasers

Only the firmware. Desktop builds can stream to loopback (simulated DACs)
and nothing else, enforced by `dac::output_permitted`
([ADR 0005](adr/0005-product-scope-and-emulator.md)). Development without
hardware happens in `tools/emulator`.

## AI

See [ai-audio.md](ai-audio.md) (on-device audio model) and
[web-suite.md](web-suite.md#llm-assistant) (LLM show design).
