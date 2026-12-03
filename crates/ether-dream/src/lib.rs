//! Sans-IO implementation of the Ether Dream DAC protocol.
//!
//! This crate only encodes/decodes bytes and contains no sockets, so it runs
//! unchanged on the ESP32-P4 firmware, on the desktop and in tests.
//!
//! Protocol summary (all multi-byte fields are **little-endian**):
//!
//! * Every DAC broadcasts a 36-byte [`Broadcast`] on UDP port [`BROADCAST_PORT`] about once per second.
//! * Control and point data use TCP port [`COMMAND_PORT`]. Every command is answered with a
//!   22-byte [`Response`] that carries a fresh [`DacStatus`].
//! * On connect, the DAC sends a response as if it had received a ping.
//!
//! Reference: <https://ether-dream.com/protocol.html>
#![no_std]

mod command;
mod estimator;
mod point;
mod status;

pub use command::{Command, EncodeError, encode_data};
pub use estimator::BufferEstimator;
pub use point::{CONTROL_RATE_CHANGE, DacPoint};
pub use status::{
    Broadcast, DacStatus, LightEngineState, ParseError, PlaybackState, Response, ResponseKind,
};

/// UDP port the DAC broadcasts its presence on.
pub const BROADCAST_PORT: u16 = 7654;
/// TCP port for commands and point data.
pub const COMMAND_PORT: u16 = 7765;
