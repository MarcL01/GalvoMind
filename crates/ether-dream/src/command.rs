//! Command encoding.

use crate::point::DacPoint;

/// Commands that fit in a fixed-size buffer. Point data is encoded with [`encode_data`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    /// `?` – request a status response.
    Ping,
    /// `p` – move from idle to prepared; required before sending points.
    Prepare,
    /// `b` – start playback at `point_rate` points per second.
    Begin { point_rate: u32 },
    /// `q` – queue a rate change, applied at the next point with [`crate::CONTROL_RATE_CHANGE`].
    QueueRate { point_rate: u32 },
    /// `s` – stop playback and return to idle (blanks output).
    Stop,
    /// `0x00` – emergency stop.
    EmergencyStop,
    /// `c` – clear an emergency-stop condition.
    ClearEmergencyStop,
}

/// Errors produced while encoding.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EncodeError {
    BufferTooSmall { needed: usize },
    TooManyPoints,
}

impl core::fmt::Display for EncodeError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::BufferTooSmall { needed } => {
                write!(f, "output buffer too small, need {needed} bytes")
            }
            Self::TooManyPoints => f.write_str("more than u16::MAX points in one data command"),
        }
    }
}

impl core::error::Error for EncodeError {}

impl Command {
    /// The command byte the DAC echoes back in its [`crate::Response`].
    #[must_use]
    pub fn opcode(self) -> u8 {
        match self {
            Self::Ping => b'?',
            Self::Prepare => b'p',
            Self::Begin { .. } => b'b',
            Self::QueueRate { .. } => b'q',
            Self::Stop => b's',
            Self::EmergencyStop => 0x00,
            Self::ClearEmergencyStop => b'c',
        }
    }

    /// Encode into a fixed buffer; returns the number of bytes used.
    #[must_use]
    pub fn encode(self) -> ([u8; 7], usize) {
        let mut out = [0u8; 7];
        out[0] = self.opcode();
        let len = match self {
            Self::Begin { point_rate } => {
                // low_water_mark (u16) is unused by current firmware; send 0.
                out[1..3].copy_from_slice(&0u16.to_le_bytes());
                out[3..7].copy_from_slice(&point_rate.to_le_bytes());
                7
            }
            Self::QueueRate { point_rate } => {
                out[1..5].copy_from_slice(&point_rate.to_le_bytes());
                5
            }
            _ => 1,
        };
        (out, len)
    }
}

/// Opcode of the data command.
pub const DATA_OPCODE: u8 = b'd';

/// Encode a `d` (write data) command into `out`; returns bytes written.
///
/// # Errors
/// Fails if `out` is too small or there are more than `u16::MAX` points.
pub fn encode_data(points: &[DacPoint], out: &mut [u8]) -> Result<usize, EncodeError> {
    let n = u16::try_from(points.len()).map_err(|_| EncodeError::TooManyPoints)?;
    let needed = 3 + points.len() * DacPoint::SIZE;
    if out.len() < needed {
        return Err(EncodeError::BufferTooSmall { needed });
    }
    out[0] = DATA_OPCODE;
    out[1..3].copy_from_slice(&n.to_le_bytes());
    for (p, chunk) in points
        .iter()
        .zip(out[3..needed].as_chunks_mut::<{ DacPoint::SIZE }>().0)
    {
        p.encode(chunk);
    }
    Ok(needed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn begin_layout() {
        let (buf, len) = Command::Begin { point_rate: 30_000 }.encode();
        assert_eq!(len, 7);
        assert_eq!(buf[0], b'b');
        assert_eq!(&buf[3..7], &30_000u32.to_le_bytes());
    }

    #[test]
    fn data_layout() {
        let pts = [DacPoint::default(); 3];
        let mut buf = [0u8; 64];
        let n = encode_data(&pts, &mut buf).unwrap();
        assert_eq!(n, 3 + 3 * 18);
        assert_eq!(buf[0], b'd');
        assert_eq!(u16::from_le_bytes([buf[1], buf[2]]), 3);
        assert!(matches!(
            encode_data(&pts, &mut [0u8; 10]),
            Err(EncodeError::BufferTooSmall { .. })
        ));
    }
}
