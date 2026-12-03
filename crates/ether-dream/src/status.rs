//! DAC status, discovery broadcast and command response decoding.

/// Errors produced while decoding packets from a DAC.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParseError {
    /// The buffer is shorter than the structure being decoded.
    TooShort { expected: usize, got: usize },
    /// Unknown response byte (not `a`, `F`, `I` or `!`).
    UnknownResponse(u8),
}

impl core::fmt::Display for ParseError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::TooShort { expected, got } => {
                write!(f, "packet too short: expected {expected} bytes, got {got}")
            }
            Self::UnknownResponse(b) => write!(f, "unknown response byte 0x{b:02x}"),
        }
    }
}

impl core::error::Error for ParseError {}

fn need(buf: &[u8], expected: usize) -> Result<(), ParseError> {
    if buf.len() < expected {
        Err(ParseError::TooShort {
            expected,
            got: buf.len(),
        })
    } else {
        Ok(())
    }
}

fn u16_at(b: &[u8], i: usize) -> u16 {
    u16::from_le_bytes([b[i], b[i + 1]])
}

fn u32_at(b: &[u8], i: usize) -> u32 {
    u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]])
}

/// State of the laser light engine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LightEngineState {
    Ready,
    Warmup,
    Cooldown,
    EmergencyStop,
    Unknown(u8),
}

impl From<u8> for LightEngineState {
    fn from(v: u8) -> Self {
        match v {
            0 => Self::Ready,
            1 => Self::Warmup,
            2 => Self::Cooldown,
            3 => Self::EmergencyStop,
            other => Self::Unknown(other),
        }
    }
}

/// State of the playback system.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaybackState {
    Idle,
    Prepared,
    Playing,
    Unknown(u8),
}

impl From<u8> for PlaybackState {
    fn from(v: u8) -> Self {
        match v {
            0 => Self::Idle,
            1 => Self::Prepared,
            2 => Self::Playing,
            other => Self::Unknown(other),
        }
    }
}

/// The 20-byte `dac_status` structure.
///
/// Flag fields are kept raw; their bit meanings are documented in
/// `docs/ether-dream-protocol.md` and must be verified against real hardware.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DacStatus {
    pub protocol: u8,
    pub light_engine_state: LightEngineState,
    pub playback_state: PlaybackState,
    pub source: u8,
    pub light_engine_flags: u16,
    pub playback_flags: u16,
    pub source_flags: u16,
    /// Number of points currently queued in the DAC's buffer.
    pub buffer_fullness: u16,
    /// Current playback rate in points per second.
    pub point_rate: u32,
    /// Points played since playback started.
    pub point_count: u32,
}

impl DacStatus {
    pub const SIZE: usize = 20;

    /// Decode a status block.
    ///
    /// # Errors
    /// Returns [`ParseError::TooShort`] if `b` holds fewer than [`Self::SIZE`] bytes.
    pub fn parse(b: &[u8]) -> Result<Self, ParseError> {
        need(b, Self::SIZE)?;
        Ok(Self {
            protocol: b[0],
            light_engine_state: b[1].into(),
            playback_state: b[2].into(),
            source: b[3],
            light_engine_flags: u16_at(b, 4),
            playback_flags: u16_at(b, 6),
            source_flags: u16_at(b, 8),
            buffer_fullness: u16_at(b, 10),
            point_rate: u32_at(b, 12),
            point_count: u32_at(b, 16),
        })
    }

    /// Encode a status block (used by the fake DAC and tests).
    pub fn encode(&self, out: &mut [u8; Self::SIZE]) {
        let le = |s: LightEngineState| match s {
            LightEngineState::Ready => 0,
            LightEngineState::Warmup => 1,
            LightEngineState::Cooldown => 2,
            LightEngineState::EmergencyStop => 3,
            LightEngineState::Unknown(v) => v,
        };
        let pb = |s: PlaybackState| match s {
            PlaybackState::Idle => 0,
            PlaybackState::Prepared => 1,
            PlaybackState::Playing => 2,
            PlaybackState::Unknown(v) => v,
        };
        out[0] = self.protocol;
        out[1] = le(self.light_engine_state);
        out[2] = pb(self.playback_state);
        out[3] = self.source;
        out[4..6].copy_from_slice(&self.light_engine_flags.to_le_bytes());
        out[6..8].copy_from_slice(&self.playback_flags.to_le_bytes());
        out[8..10].copy_from_slice(&self.source_flags.to_le_bytes());
        out[10..12].copy_from_slice(&self.buffer_fullness.to_le_bytes());
        out[12..16].copy_from_slice(&self.point_rate.to_le_bytes());
        out[16..20].copy_from_slice(&self.point_count.to_le_bytes());
    }
}

/// The 36-byte UDP discovery broadcast.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Broadcast {
    pub mac_address: [u8; 6],
    pub hw_revision: u16,
    pub sw_revision: u16,
    /// Size of the DAC's point buffer.
    pub buffer_capacity: u16,
    pub max_point_rate: u32,
    pub status: DacStatus,
}

impl Broadcast {
    pub const SIZE: usize = 36;

    /// Decode a discovery broadcast.
    ///
    /// # Errors
    /// Returns [`ParseError::TooShort`] for truncated packets.
    pub fn parse(b: &[u8]) -> Result<Self, ParseError> {
        need(b, Self::SIZE)?;
        let mut mac_address = [0u8; 6];
        mac_address.copy_from_slice(&b[0..6]);
        Ok(Self {
            mac_address,
            hw_revision: u16_at(b, 6),
            sw_revision: u16_at(b, 8),
            buffer_capacity: u16_at(b, 10),
            max_point_rate: u32_at(b, 12),
            status: DacStatus::parse(&b[16..36])?,
        })
    }

    pub fn encode(&self, out: &mut [u8; Self::SIZE]) {
        out[0..6].copy_from_slice(&self.mac_address);
        out[6..8].copy_from_slice(&self.hw_revision.to_le_bytes());
        out[8..10].copy_from_slice(&self.sw_revision.to_le_bytes());
        out[10..12].copy_from_slice(&self.buffer_capacity.to_le_bytes());
        out[12..16].copy_from_slice(&self.max_point_rate.to_le_bytes());
        let mut st = [0u8; DacStatus::SIZE];
        self.status.encode(&mut st);
        out[16..36].copy_from_slice(&st);
    }
}

/// Outcome of a command as reported by the DAC.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResponseKind {
    /// `a`: command accepted.
    Ack,
    /// `F`: write rejected because the point buffer is full.
    NakFull,
    /// `I`: invalid command (e.g. wrong state).
    NakInvalid,
    /// `!`: rejected because the DAC is in an emergency-stop condition.
    NakStop,
}

impl ResponseKind {
    #[must_use]
    pub fn byte(self) -> u8 {
        match self {
            Self::Ack => b'a',
            Self::NakFull => b'F',
            Self::NakInvalid => b'I',
            Self::NakStop => b'!',
        }
    }
}

/// The 22-byte response sent after every command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Response {
    pub kind: ResponseKind,
    /// The command byte this response answers.
    pub command: u8,
    pub status: DacStatus,
}

impl Response {
    pub const SIZE: usize = 22;

    /// Decode a command response.
    ///
    /// # Errors
    /// Fails on truncated packets or unknown response bytes.
    pub fn parse(b: &[u8]) -> Result<Self, ParseError> {
        need(b, Self::SIZE)?;
        let kind = match b[0] {
            b'a' => ResponseKind::Ack,
            b'F' => ResponseKind::NakFull,
            b'I' => ResponseKind::NakInvalid,
            b'!' => ResponseKind::NakStop,
            other => return Err(ParseError::UnknownResponse(other)),
        };
        Ok(Self {
            kind,
            command: b[1],
            status: DacStatus::parse(&b[2..22])?,
        })
    }

    pub fn encode(&self, out: &mut [u8; Self::SIZE]) {
        out[0] = self.kind.byte();
        out[1] = self.command;
        let mut st = [0u8; DacStatus::SIZE];
        self.status.encode(&mut st);
        out[2..22].copy_from_slice(&st);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_status() -> DacStatus {
        DacStatus {
            protocol: 0,
            light_engine_state: LightEngineState::Ready,
            playback_state: PlaybackState::Playing,
            source: 0,
            light_engine_flags: 0,
            playback_flags: 0b1,
            source_flags: 0,
            buffer_fullness: 1234,
            point_rate: 30_000,
            point_count: 0xDEAD_BEEF,
        }
    }

    #[test]
    fn status_roundtrip() {
        let s = sample_status();
        let mut buf = [0u8; DacStatus::SIZE];
        s.encode(&mut buf);
        assert_eq!(DacStatus::parse(&buf).unwrap(), s);
        // Spot-check little-endian layout.
        assert_eq!(&buf[10..12], &1234u16.to_le_bytes());
    }

    #[test]
    fn broadcast_roundtrip() {
        let b = Broadcast {
            mac_address: [0, 1, 2, 3, 4, 5],
            hw_revision: 2,
            sw_revision: 3,
            buffer_capacity: 1799,
            max_point_rate: 100_000,
            status: sample_status(),
        };
        let mut buf = [0u8; Broadcast::SIZE];
        b.encode(&mut buf);
        assert_eq!(Broadcast::parse(&buf).unwrap(), b);
    }

    #[test]
    fn response_rejects_garbage() {
        let mut buf = [0u8; Response::SIZE];
        buf[0] = b'x';
        assert_eq!(
            Response::parse(&buf),
            Err(ParseError::UnknownResponse(b'x'))
        );
        assert!(matches!(
            Response::parse(&buf[..5]),
            Err(ParseError::TooShort { .. })
        ));
    }
}
