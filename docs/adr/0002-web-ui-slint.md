# ADR 0002: Slint for the web suite as well as the device screen

**Status:** accepted (supersedes the earlier Leptos plan)

## Context

The device screen is Slint. For the web suite we first chose Leptos (DOM),
because Slint's WASM build renders to a `<canvas>`: no native text
input/IME, no DOM accessibility, no browser drag-and-drop, and a larger
download. The project owner chose Slint for the web as well, to keep one UI
toolkit and one language across device, desktop and browser.

## Decision

- Device screen: **Slint** (`crates/ui-device`), software renderer.
- Design suite: **Slint** (`crates/suite-ui`), one crate built two ways:
  - **browser**: `web/` compiles it to WASM (winit + FemtoVG/WebGL), built with
    `wasm-pack` via `cargo xtask web` and served from the device's `www`
    flash partition;
  - **desktop**: the emulator opens the same suite natively.
- Laser previews use one rasteriser, `crates/laser-preview` (additive
  beams + glow, pure Rust), in the suite, the emulator and the MCP server.
- "Web shows exactly what the device shows" is still met by **streaming the
  device's own pixels** ([ADR 0003](0003-display-mirror-pixel-streaming.md)),
  not by running `ui-device` in the browser.

## Consequences

- One toolkit, and the suite can be developed and debugged natively (fast
  rebuilds, a real debugger) before it is ever loaded in a browser.
- **Size:** the release bundle is ~5.4 MB raw / ~1.65 MiB gzipped with
  `opt-level = "z"`, fat LTO and `panic = "abort"` (set by `cargo xtask web`
  for the wasm build only). The `www` partition is 2 MiB, so
  `cargo xtask ci` enforces that budget. If it grows: `wasm-opt -Oz`, trim
  features, enlarge `www` (flash has room) or serve from microSD.
- **Canvas UI limits:** text entry, copy/paste, file import and accessibility
  are weaker than in a DOM app. File import (ILDA, show JSON) will use a small
  `web-sys` file picker bridge; anything Slint can't do well gets a thin DOM
  helper rather than a second UI framework.
- First load is slower than a DOM app; the bundle is cached after that.
