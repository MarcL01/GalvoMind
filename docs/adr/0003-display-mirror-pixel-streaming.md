# ADR 0003: Mirror the 2" display by streaming dirty rectangles

**Status:** accepted

## Options

1. **State mirroring:** run the same Slint UI in the browser and sync state.
   Looks similar, but pressed states, scroll positions and animation timing
   drift, so it isn't "exactly" the device.
2. **Pixel streaming:** send the device framebuffer's dirty rectangles over
   WebSocket and send touches back.

## Decision

Option 2. Wire format in `api_types::display` (12-byte header, raw or RLE
RGB565; RLE chosen per rectangle when smaller). A new subscriber gets a full
frame first, then deltas. Touch events are injected into the same
`MinimalSoftwareWindow` as the physical touch controller.

## Consequences

- Bandwidth: a full frame is 150 KB raw; typical UI changes are a few KB with
  RLE. Fine on Wi-Fi 6. Slow clients get frames dropped (per-client queue cap),
  never delayed.
- The browser side is just a canvas plus a WebSocket, which is easy to embed
  in an iframe.
