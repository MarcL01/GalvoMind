//! HTTP + WebSocket server (core 0).
//!
//! | Route                      | Auth | Purpose                                  |
//! |----------------------------|------|------------------------------------------|
//! | `GET /`, `/assets/*`       | no   | Web suite (WASM), gzip from `www` partition |
//! | `GET /api/status`          | no   | `api_types::DeviceStatus`                |
//! | `GET /api/auth/challenge`  | no   | Nonce for the password handshake         |
//! | `POST /api/auth/login`     | no   | HMAC proof -> session token              |
//! | `GET/PUT /api/presets/*`   | PUT  | Preset library (`show-model` JSON)       |
//! | `GET/PUT /api/shows/*`     | PUT  | Shows                                    |
//! | `POST /api/command`        | yes  | `api_types::Command`                     |
//! | `GET /ws`                  | mixed| Status push, display mirror (binary), commands need token |
//!
//! TODO(phase-1): EspHttpServer with CONFIG_HTTPD_WS_SUPPORT, routes above,
//! token store with expiry, per-client WS send queues (drop frames, never
//! block the UI), rate-limit login attempts.

use std::sync::mpsc::Sender;

use crate::config::Config;
use crate::display::{MirrorHub, RemoteTouch};

pub struct Web;

pub fn start(_cfg: &Config, _engine: engine::EngineHandle, _mirror: MirrorHub, _touch: Sender<RemoteTouch>) -> anyhow::Result<Web> {
    log::info!("web: server not implemented yet (phase 1)");
    Ok(Web)
}
