# ADR 0004: Ethernet for lasers, Wi-Fi for control

**Status:** accepted

## Decision

Ether Dreams connect only to the P4's Ethernet port (directly or via a dumb
switch). The P4 serves DHCP there and listens for discovery broadcasts. Wi-Fi
joins the user's LAN for the web suite.

## Why

- Laser data is continuous (1.8 MB/s for 100 kpps) and latency-sensitive;
  wired Ethernet avoids Wi-Fi retries and airtime contention.
- Isolation: guests on the Wi-Fi can't reach the DACs directly, so the
  password gate on the P4 is the only way to control output.
- Works with zero infrastructure (no router) on the laser side.

## Consequences

- The P4 bridges the two networks only through its own API; there's no
  routing between them.
- If a user plugs the laser switch into a LAN that already has DHCP, the
  P4's DHCP server must be turned off (setting in phase 2).
