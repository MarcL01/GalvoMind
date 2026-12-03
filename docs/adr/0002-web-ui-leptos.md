# ADR 0002: Leptos (Rust/WASM) for the web suite; Slint for the device screen

**Status:** accepted (revisit if Slint's web backend changes the tradeoff)

## Context

We wanted to consider Slint for the web UI too. Slint can target WASM, but it
renders to a canvas: no native text input/IME, no DOM accessibility, no
native file drag-and-drop, and a bigger download. The design suite is
form-heavy (preset parameters, timelines, settings, file import).

## Decision

- Device screen: **Slint** (`ui-device`), software renderer.
- Web suite: **Leptos** CSR built with `trunk`.
- "Web shows exactly what the device shows": **stream the device's own
  pixels** ([ADR 0003](0003-display-mirror-pixel-streaming.md)) instead of
  re-running Slint in the browser.

## Consequences

- Everything stays Rust; shared crates (`api-types`, `show-model`,
  `show-engine`, `laser-core`) compile into both the firmware and the web app.
- The mirror is exact by construction, including animations and transient
  states, because there's only one UI instance.
