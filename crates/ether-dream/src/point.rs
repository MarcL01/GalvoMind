//! The 18-byte point format used by the `d` (data) command.

/// When set in [`DacPoint::control`], the DAC switches to the next queued
/// point rate (see [`crate::Command::QueueRate`]) when it plays this point.
pub const CONTROL_RATE_CHANGE: u16 = 0x8000;

/// One point as sent on the wire.
///
/// `x`/`y` span the full `i16` range. Colour channels are 16-bit; most DACs
/// only use the top bits.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DacPoint {
    pub control: u16,
    pub x: i16,
    pub y: i16,
    pub r: u16,
    pub g: u16,
    pub b: u16,
    /// Intensity channel (often unused; we send `max(r, g, b)`).
    pub i: u16,
    pub u1: u16,
    pub u2: u16,
}

impl DacPoint {
    pub const SIZE: usize = 18;

    pub fn encode(&self, out: &mut [u8]) {
        debug_assert!(out.len() >= Self::SIZE);
        out[0..2].copy_from_slice(&self.control.to_le_bytes());
        out[2..4].copy_from_slice(&self.x.to_le_bytes());
        out[4..6].copy_from_slice(&self.y.to_le_bytes());
        out[6..8].copy_from_slice(&self.r.to_le_bytes());
        out[8..10].copy_from_slice(&self.g.to_le_bytes());
        out[10..12].copy_from_slice(&self.b.to_le_bytes());
        out[12..14].copy_from_slice(&self.i.to_le_bytes());
        out[14..16].copy_from_slice(&self.u1.to_le_bytes());
        out[16..18].copy_from_slice(&self.u2.to_le_bytes());
    }

    /// Decode one point. `b` must hold at least [`Self::SIZE`] bytes.
    #[must_use]
    pub fn decode(b: &[u8]) -> Self {
        let u = |i: usize| u16::from_le_bytes([b[i], b[i + 1]]);
        Self {
            control: u(0),
            x: u(2) as i16,
            y: u(4) as i16,
            r: u(6),
            g: u(8),
            b: u(10),
            i: u(12),
            u1: u(14),
            u2: u(16),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn point_roundtrip() {
        let p = DacPoint {
            control: CONTROL_RATE_CHANGE,
            x: -32768,
            y: 32767,
            r: 1,
            g: 2,
            b: 3,
            i: 4,
            u1: 5,
            u2: 6,
        };
        let mut buf = [0u8; DacPoint::SIZE];
        p.encode(&mut buf);
        assert_eq!(DacPoint::decode(&buf), p);
    }
}
