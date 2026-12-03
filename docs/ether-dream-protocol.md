# Ether Dream protocol notes

Implemented in `crates/ether-dream` (sans-IO). Reference:
<https://ether-dream.com/protocol.html>. All integers are **little-endian**.

| Item | Value |
|---|---|
| Discovery | UDP broadcast to port **7654**, ~1/s, 36 bytes: MAC[6], hw_rev u16, sw_rev u16, buffer_capacity u16, max_point_rate u32, `dac_status`[20] |
| Control/data | TCP port **7765**. On connect the DAC sends a response as if it had received `?`. |
| Response | 22 bytes: response u8 (`a` ACK, `F` full, `I` invalid, `!` stop), echoed command u8, `dac_status`[20] |
| `dac_status` | protocol u8, light_engine_state u8, playback_state u8, source u8, light_engine_flags u16, playback_flags u16, source_flags u16, buffer_fullness u16, point_rate u32, point_count u32 |
| Point | 18 bytes: control u16 (bit 15 = apply queued rate change), x i16, y i16, r g b i u1 u2 u16 |

Commands: `p` prepare, `b` begin (u16 low-water mark (unused), u32 rate),
`q` queue rate (u32), `d` data (u16 count + points), `s` stop, `0x00`/`0xFF`
emergency stop, `c` clear e-stop, `?` ping.

States: light engine `0 ready, 1 warmup, 2 cooldown, 3 e-stop`; playback
`0 idle, 1 prepared, 2 playing`.

To verify on hardware (phase 1):

- Exact bit meanings of `playback_flags` / `light_engine_flags` (the fake DAC
  assumes bit 1 of playback_flags = underflow).
- Behaviour after underflow (assumed: returns to idle and needs `p` + `b`).
- DHCP vs link-local fallback when connected directly to the P4.
- Buffer capacity reported by Ether Dream 2 vs 4.
