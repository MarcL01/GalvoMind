# Web suite

Served from the device's flash (`www` partition, pre-gzipped). The UI is
**Slint** (`crates/suite-ui`), compiled to WASM by `web/` with `wasm-pack`
(`cargo xtask web`); the desktop emulator runs the same UI natively. It
shares crates with the firmware: `api-types` for messages, plus
`show-model`, `show-engine` and `laser-core` for editing and previews.
Bundle budget: 2 MiB gzipped, checked by `cargo xtask ci`.

## Pages

| Page | Read-only | Unlocked |
|---|---|---|
| **Dashboard** | Status, DAC list with buffer health, audio level, embedded device display | Play/stop, blackout, brightness, enable/disable DACs |
| **Editor** | Browse presets with live preview | Layer stack (generators, colour, transform), modulation matrix (LFOs, audio features), per-projector preview, save to device |
| **Shows** | Library, timeline view | Cue timeline (beats or seconds), playlists, ILDA import (parsed in the browser with the `ilda` crate, converted to clips) |
| **Display** | Pixel-exact mirror of the 2" screen (`/display?embed=1` for iframes) | Touch the mirror to control the real UI |
| **Settings** | Firmware info | Password, Wi-Fi, laser network (DHCP server/static), projector geometry (size/offset/rotation/keystone), safety zones, colour calibration, AI settings, OTA update |

The preview runs `show-engine` + `laser-core` (blanking included) and
rasterises the points with `laser-preview` (additive beams + glow) into a
Slint image, so it shows the projector's real point output. The emulator
uses the same rasteriser for its simulated projectors.

## LLM assistant

Two ways to have an LLM design shows, both built on the **`show-model` JSON
Schema** (`galvomind-mcp schema` prints it):

### 1. In the browser, with your own API key

- The key is pasted into Settings and kept in browser `localStorage`. **It
  never touches the device.**
- The browser calls the Anthropic Messages API directly (raw HTTP from WASM;
  there's no official Rust SDK). Direct browser calls need Anthropic's
  browser-access opt-in header (`anthropic-dangerous-direct-browser-access`,
  verify against current docs). That's acceptable here because the key is the
  user's own and stays on their machine.
- Default model: **`claude-opus-5-5`** (configurable).
- Getting valid presets back: use **structured outputs**
  (`output_config.format` with the preset's JSON Schema), or a tool
  `upsert_preset` with `strict: true` and `tool_choice: auto`. (Forced
  `tool_choice` returns a 400 on current models.) Strict schemas need
  `additionalProperties: false` and full `required` lists, so the schema
  exported from `schemars` gets a small post-processing pass.
- Always check `stop_reason` (handle `refusal` / `max_tokens`) and re-validate
  the result with `serde` before saving. The LLM's output still passes the
  device safety stage.
- Flow: prompt ("slow purple tunnel that pulses on the kick") -> preset JSON
  -> instant preview in the editor -> user tweaks/saves. Iterating ("make it
  faster") sends the current preset back in the conversation.

### 2. From Claude Desktop / Claude Code via MCP

`tools/galvomind-mcp` is a **stdio MCP server running on your computer** (built
with `rmcp`), not on the ESP32. It talks to the device REST API using the
password. Planned tools: `get_status`, `list_presets`, `get_preset`,
`upsert_preset`, `list_shows`, `upsert_show`, `preview_preset` (renders a PNG
locally with `show-engine`), `play`, `stop`.

Why not run MCP on the device: an MCP server on the PC can render previews,
keep conversation-sized payloads off the microcontroller, and avoids running
another always-on authenticated service on the laser controller.

## Why Slint for the web app too

See [ADR 0002](adr/0002-web-ui-slint.md): one UI toolkit across device,
desktop and browser, and the suite can be developed natively. The costs
(canvas text input, accessibility, bundle size) and their mitigations are
listed there. The Display page still shows streamed device pixels, not a
re-rendered copy of the device UI.
