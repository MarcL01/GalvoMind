# Security model

## Goal

Anyone on the Wi-Fi network can **watch** (status, previews, the display
mirror). Only people who know the device password can **control** the laser
or change anything. Threat model: curious or mischievous people on the same
LAN, not a determined attacker with packet-capture tooling.

## Password handshake (challenge-response)

The password is never sent over the network, even though the LAN uses plain
HTTP.

1. `GET /api/auth/challenge` -> `{ nonce, expires_in_s }`: 32 random bytes,
   single use, 60 s TTL.
2. The browser computes `proof = hex(HMAC-SHA256(key = password, msg = nonce))`
   in WASM, using the same `api-types` code as the device.
3. `POST /api/auth/login { nonce, proof }` -> `{ token }` on success.
4. The token travels as an `HttpOnly; SameSite=Strict` cookie for REST calls
   and in the first WebSocket message. Mutating endpoints and WS commands
   check it.

Hardening:

- Constant-time comparison of proofs.
- Login rate limit: 5 attempts per minute per IP, with backoff after that.
- Tokens expire after 12 hours idle and are dropped on reboot.
- "Lock" button in the UI, plus a "lock all sessions" option on the touchscreen.
- Password set at build time (`GALVOMIND_CONTROL_PASSWORD`); phase 2 lets you
  change it from the touchscreen (stored in NVS as a salted hash).

## Known limitations (deliberate)

- **No TLS.** Someone sniffing Wi-Fi could steal a *session token* (not the
  password) and replay it until it expires. Mitigations if needed later:
  short-lived tokens bound to the client IP, or HTTPS with a self-signed cert
  (esp-tls supports it, at the cost of a browser warning).
- The **touchscreen is always trusted**: physical access means control. That's
  intended, since the person at the screen can also pull the plug or hit the
  e-stop.
- LLM API keys entered in the web suite stay in the **browser's** local
  storage. They are never uploaded to the device.
