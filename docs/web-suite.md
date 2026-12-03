# Web suite

Served from the device's flash (`www` partition, pre-gzipped), built with
**Leptos** (Rust -> WASM) using `trunk`. It shares crates with the firmware:
`api-types` for messages, plus `show-model`, `show-engine` and `laser-core`
for editing and previews.

## Pages

| Page | Read-only | Unlocked |
|---|---|---|
| **Dashboard** | Status, DAC list with buffer health, audio level, embedded device display | Play/stop, blackout, brightness, enable/disable DACs |
| **Editor** | Browse presets with live preview | Layer stack (generators, colour, transform), modulation matrix (LFOs, audio features), per-projector preview, save to device |
| **Shows** | Library, timeline view | Cue timeline (beats or seconds), playlists, ILDA import (parsed in the browser with the `ilda` crate, converted to clips) |
| **Display** | Pixel-exact mirror of the 2" screen (`/display?embed=1` for iframes) | Touch the mirror to control the real UI |
| **Settings** | Firmware info | Password, Wi-Fi, laser network (DHCP server/static), projector geometry (size/offset/rotation/keystone), safety zones, colour calibration, AI settings, OTA update |

The preview renderer uses `show-engine` + `laser-core` in WASM and draws to a
canvas (WebGL2 later, with beam persistence/glow), so it shows the projector's
real point output, including blanking.

## LLM assistant

Two ways to have an LLM design shows, both built on the **`show-model` JSON
Schema** (`laser-mcp schema` prints it):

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

`tools/laser-mcp` is a **stdio MCP server running on your computer** (built
with `rmcp`), not on the ESP32. It talks to the device REST API using the
password. Planned tools: `get_status`, `list_presets`, `get_preset`,
`upsert_preset`, `list_shows`, `upsert_show`, `preview_preset` (renders a PNG
locally with `show-engine`), `play`, `stop`.

Why not run MCP on the device: an MCP server on the PC can render previews,
keep conversation-sized payloads off the microcontroller, and avoids running
another always-on authenticated service on the laser controller.

## Why Leptos and not Slint for the web app

See [ADR 0002](adr/0002-web-ui-leptos.md). Short version: Slint is ideal for
the 2" screen. A desktop-class editor (forms, text input, file import,
drag-and-drop timeline, accessibility) fits the DOM better, and the
"identical to the device" requirement is met by streaming real device pixels
rather than re-rendering Slint in the browser.
