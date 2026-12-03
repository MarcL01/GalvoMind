# ADR 0005: Product scope, ESP32-only DAC output, desktop emulator

**Status:** accepted

## Context

The suite could have been a standalone desktop app that drives DACs itself.
The project owner chose a single production shape: **the ESP32-P4 is the
controller**, and browsers (or the MCP server) are clients of it. Development
still has to be possible without the board.

## Decision

1. **Production:** the ESP32 hosts the web suite and is the only thing that
   streams to Ether Dreams. Phones and laptops use the suite in a browser.
2. **Only the firmware may drive real DACs.** This is enforced in code, not
   only by convention: `dac::output_permitted(addr)` is
   `cfg!(target_os = "espidf") || addr.is_loopback()`.
   - `EtherDream::connect` refuses anything else with
     `DacError::NotPermitted`, and the engine's streamer gives up on that DAC.
   - Discovery ignores non-permitted senders and is **off by default** on
     desktop builds (`EngineConfig::discovery_port`).
   - Tested in `crates/dac/tests/output_policy.rs`.
3. **Desktop emulator (`tools/emulator`)** for development. It runs the real
   `engine`, the real 2" UI (`ui-device`), simulated Ether Dreams on loopback
   with live beam previews (add up to four; unplug/replug to test
   reconnection), and the design suite with the device screen mirrored into
   its Display page. Phase 1 adds the device HTTP/WebSocket API to it, so the
   browser build of the suite can be developed against the emulator.

## Consequences

- No accidental laser output from a laptop: a bug in desktop code can't light
  a projector on the LAN.
- `tools/fake-dac` still binds `0.0.0.0` so the *firmware* can be tested
  against a PC pretending to be a DAC; the policy limits who may send, not who
  may listen.
- Anyone who wants PC-driven output must change the policy in source, which
  is a deliberate, reviewable act.
