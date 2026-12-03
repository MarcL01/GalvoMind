//! Password handshake (see `docs/security.md`).
//!
//! Anyone on the LAN gets read-only access. To control the laser, the browser
//! proves it knows the device password **without sending it**:
//!
//! 1. `GET /api/auth/challenge` -> [`Challenge`] (random nonce, single use, short TTL)
//! 2. browser computes `HMAC-SHA256(key = password, msg = nonce)`, hex-encoded
//! 3. `POST /api/auth/login` with [`LoginRequest`] -> [`LoginResponse`] (session token)
//! 4. the token goes in a cookie / WS first message; mutating endpoints require it.
//!
//! The HMAC implementation is added in phase 1 (`hmac` + `sha2`, both `no_std`
//! and WASM friendly) so the same code runs on the device and in the browser.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Challenge {
    /// Hex-encoded random nonce.
    pub nonce: String,
    pub expires_in_s: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LoginRequest {
    pub nonce: String,
    /// Hex `HMAC-SHA256(password, nonce)`.
    pub proof: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LoginResponse {
    pub token: String,
    pub expires_in_s: u32,
}
