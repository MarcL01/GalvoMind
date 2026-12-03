//! DAC abstraction and network drivers.
//!
//! Everything here uses plain `std::net`, which ESP-IDF provides via lwIP, so
//! the same driver runs on the ESP32-P4 and on a desktop. The engine only talks
//! to the [`LaserOutput`] trait, so adding IDN (ILDA Digital Network) or other
//! network DACs later is a new module, not a rewrite.

pub mod discovery;
pub mod etherdream;
#[cfg(feature = "sim")]
pub mod sim;

use core::fmt;
use std::net::IpAddr;

use laser_core::Point;

/// Stable identifier of a DAC (its MAC address for Ether Dream).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct DacId(pub [u8; 6]);

impl fmt::Display for DacId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let m = self.0;
        write!(
            f,
            "{:02x}:{:02x}:{:02x}:{:02x}:{:02x}:{:02x}",
            m[0], m[1], m[2], m[3], m[4], m[5]
        )
    }
}

/// Which protocol a DAC speaks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DacKind {
    EtherDream { hw_revision: u16, sw_revision: u16 },
}

/// A DAC found on the laser network.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DacInfo {
    pub id: DacId,
    pub kind: DacKind,
    pub addr: IpAddr,
    /// TCP command port (always 7765 on real Ether Dreams; simulated DACs
    /// on loopback each get their own).
    pub port: u16,
    pub buffer_capacity: u16,
    pub max_point_rate: u32,
}

#[derive(Debug, thiserror::Error)]
pub enum DacError {
    #[error("network I/O: {0}")]
    Io(#[from] std::io::Error),
    #[error("protocol: {0}")]
    Protocol(#[from] ether_dream::ParseError),
    #[error("DAC rejected command 0x{command:02x}: {kind:?}")]
    Nak {
        kind: ether_dream::ResponseKind,
        command: u8,
    },
    #[error("DAC is in emergency stop")]
    EmergencyStop,
    #[error("output to {0} refused: only the ESP32 firmware may drive real DACs (ADR 0005)")]
    NotPermitted(IpAddr),
}

/// Whether this build may stream to a DAC at `addr`.
///
/// Real laser output is reserved for the ESP32 firmware. Every other build
/// (emulator, tools, tests) can only reach simulated DACs on loopback, so a
/// desktop tool can never fire a real projector by accident. See ADR 0005.
#[must_use]
pub fn output_permitted(addr: IpAddr) -> bool {
    cfg!(target_os = "espidf") || addr.is_loopback()
}

/// A connected, streaming laser output. One instance per DAC, owned by that
/// DAC's streamer task on the real-time core.
pub trait LaserOutput: Send {
    fn info(&self) -> &DacInfo;
    /// Points that can be written now to stay at the configured latency target.
    fn writable(&mut self) -> usize;
    /// Queue points. Must already have passed the safety stage.
    ///
    /// # Errors
    /// Network failures, protocol errors or an emergency stop on the DAC.
    fn write(&mut self, points: &[Point]) -> Result<(), DacError>;
    /// Stop output (laser blanks).
    ///
    /// # Errors
    /// Network or protocol failures.
    fn stop(&mut self) -> Result<(), DacError>;
}

/// Convert a normalised point to the Ether Dream wire format.
#[must_use]
pub fn to_ether_dream(p: &Point) -> ether_dream::DacPoint {
    let (r, g, b) = (
        Point::channel_to_u16(p.r),
        Point::channel_to_u16(p.g),
        Point::channel_to_u16(p.b),
    );
    ether_dream::DacPoint {
        control: 0,
        x: Point::coord_to_i16(p.x),
        y: Point::coord_to_i16(p.y),
        r,
        g,
        b,
        i: r.max(g).max(b),
        u1: 0,
        u2: 0,
    }
}
