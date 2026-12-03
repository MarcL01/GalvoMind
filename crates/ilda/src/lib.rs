//! ILDA Image Data Transfer Format (`.ild`) support.
//!
//! ILDA files are **big-endian**. Each section starts with a 32-byte header;
//! a header with zero records marks end-of-file.
//!
//! Status: header parsing only. TODO(phase-3): record formats 0/1/4/5, palette
//! (format 2), writer, conversion to [`laser_core::Frame`].
#![no_std]
extern crate alloc;

/// Point record format declared in a section header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    /// 3D, palette colour.
    Indexed3D,
    /// 2D, palette colour.
    Indexed2D,
    /// Colour palette.
    Palette,
    /// 3D, true colour.
    TrueColor3D,
    /// 2D, true colour.
    TrueColor2D,
}

impl Format {
    #[must_use]
    pub fn from_code(code: u8) -> Option<Self> {
        Some(match code {
            0 => Self::Indexed3D,
            1 => Self::Indexed2D,
            2 => Self::Palette,
            4 => Self::TrueColor3D,
            5 => Self::TrueColor2D,
            _ => return None,
        })
    }

    /// Size in bytes of one record of this format.
    #[must_use]
    pub fn record_size(self) -> usize {
        match self {
            Self::Indexed3D | Self::TrueColor2D => 8,
            Self::Indexed2D => 6,
            Self::Palette => 3,
            Self::TrueColor3D => 10,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    TooShort,
    BadMagic,
    UnknownFormat(u8),
}

/// A 32-byte ILDA section header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Header {
    pub format: Format,
    pub name: [u8; 8],
    pub company: [u8; 8],
    pub record_count: u16,
    pub frame_number: u16,
    pub total_frames: u16,
    pub projector: u8,
}

impl Header {
    pub const SIZE: usize = 32;

    /// # Errors
    /// Fails on short input, missing `ILDA` magic or an unknown format code.
    pub fn parse(b: &[u8]) -> Result<Self, Error> {
        if b.len() < Self::SIZE {
            return Err(Error::TooShort);
        }
        if &b[0..4] != b"ILDA" {
            return Err(Error::BadMagic);
        }
        let format = Format::from_code(b[7]).ok_or(Error::UnknownFormat(b[7]))?;
        let be = |i: usize| u16::from_be_bytes([b[i], b[i + 1]]);
        let mut name = [0u8; 8];
        let mut company = [0u8; 8];
        name.copy_from_slice(&b[8..16]);
        company.copy_from_slice(&b[16..24]);
        Ok(Self {
            format,
            name,
            company,
            record_count: be(24),
            frame_number: be(26),
            total_frames: be(28),
            projector: b[30],
        })
    }

    /// True for the terminating header.
    #[must_use]
    pub fn is_end(&self) -> bool {
        self.record_count == 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_header() {
        let mut b = [0u8; 32];
        b[0..4].copy_from_slice(b"ILDA");
        b[7] = 5;
        b[8..12].copy_from_slice(b"test");
        b[24..26].copy_from_slice(&42u16.to_be_bytes());
        let h = Header::parse(&b).unwrap();
        assert_eq!(h.format, Format::TrueColor2D);
        assert_eq!(h.record_count, 42);
        assert!(!h.is_end());
        b[0] = b'X';
        assert_eq!(Header::parse(&b), Err(Error::BadMagic));
    }
}
