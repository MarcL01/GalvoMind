# Laser safety

> Software is **not** a safety system. Use projectors with a working hardware
> interlock and an accessible emergency stop, follow your local regulations
> (e.g. FDA/CDRH variances in the US), and never scan an audience unless the
> projector is set up and measured for it.

What the software does to reduce risk:

| Layer | Where | Behaviour |
|---|---|---|
| Safety stage | `laser-core::safety` | Final step before every DAC: brightness cap, projection-window clamp, blank zones, static-beam detection (a frame whose lit points fit in a tiny area is blanked). Unit-tested. |
| No path around it | `engine` | Every frame, whether from presets, shows, ILDA files, the AI model or an LLM, goes through the same stage. Nothing writes raw points to a DAC. |
| Stall = dark | streamer | If rendering stops, the DAC buffer drains (~30 ms) and the Ether Dream stops output. Streamers also `stop` the DAC on shutdown. |
| Blackout | touchscreen, web | Big **BLACKOUT** button on the device and in the web UI; an e-stop command on the API. |
| Ether Dream e-stop | `ether-dream` | Supports the protocol's emergency-stop and clear commands. Leftover e-stop states are only cleared on a deliberate connect, never automatically during a show. |
| Config guard | web (phase 2) | Changing safety zones, brightness caps or scan limits needs the password plus a confirmation step. |

TODO (phase 2): scan-rate limiting per projector, minimum-velocity checks for
lit segments, and per-projector safety profiles with a "requires re-arm after
boot" setting.
