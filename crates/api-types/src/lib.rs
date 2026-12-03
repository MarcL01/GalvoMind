//! Types shared by the firmware's HTTP/WebSocket server and the web app.
//!
//! Compiled into both the device firmware and the WASM web app, so the two
//! sides can never disagree about message shapes.

pub mod auth;
pub mod display;

use serde::{Deserialize, Serialize};

/// Snapshot of device state, pushed to every WebSocket client (no auth needed).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeviceStatus {
    pub firmware_version: String,
    pub uptime_s: u64,
    pub playback: Playback,
    pub master_brightness: f32,
    pub dacs: Vec<DacSummary>,
    pub audio: AudioSummary,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum Playback {
    Stopped,
    Blackout,
    Preset { id: String },
    Show { id: String, position_s: f32 },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DacSummary {
    pub id: String,
    pub kind: String,
    pub ip: String,
    pub connected: bool,
    pub enabled: bool,
    pub buffer_fullness: u16,
    pub point_rate: u32,
    pub underflows: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct AudioSummary {
    pub level: f32,
    pub bpm: Option<f32>,
    pub ai_enabled: bool,
}

/// Mutating commands. The server rejects these unless the session is authenticated.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum Command {
    Stop,
    Blackout,
    PlayPreset {
        id: String,
    },
    PlayShow {
        id: String,
    },
    SetMasterBrightness {
        value: f32,
    },
    SetDacEnabled {
        id: String,
        enabled: bool,
    },
    /// Inject a touch into the device UI from the remote display page.
    DisplayTouch {
        x: u16,
        y: u16,
        phase: TouchPhase,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TouchPhase {
    Down,
    Move,
    Up,
}

/// Browser -> device WebSocket text messages.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ClientMsg {
    Command {
        command: Command,
    },
    /// Start/stop the binary display-mirror stream on this socket.
    SubscribeDisplay {
        enabled: bool,
    },
}

/// Device -> browser WebSocket text messages (display frames are binary, see [`display`]).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ServerMsg {
    Status { status: DeviceStatus },
    CommandRejected { reason: String },
    Log { level: String, message: String },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_json_shape() {
        let m = ClientMsg::Command {
            command: Command::PlayPreset { id: "a".into() },
        };
        let j = serde_json::to_string(&m).unwrap();
        assert_eq!(
            j,
            r#"{"type":"command","command":{"cmd":"play_preset","id":"a"}}"#
        );
    }
}
