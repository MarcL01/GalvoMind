//! Binary wire format for mirroring the 240x320 device display to the browser.
//!
//! The device renders its Slint UI into a framebuffer; every dirty rectangle
//! that is pushed to the physical LCD is also sent to subscribed browsers.
//! Touch input from the browser is injected back into the *same* Slint window,
//! so the web view is pixel-identical to the real screen.
//!
//! Message layout (little-endian):
//!
//! ```text
//! 0  u8   magic 0xD5
//! 1  u8   version (1)
//! 2  u8   encoding (0 = raw RGB565, 1 = RLE RGB565)
//! 3  u8   reserved
//! 4  u16  x
//! 6  u16  y
//! 8  u16  width
//! 10 u16  height
//! 12 ..   payload
//! ```
//! RLE payload: repeated `(count: u16, pixel: u16)` pairs.

pub const WIDTH: u16 = 240;
pub const HEIGHT: u16 = 320;
pub const MAGIC: u8 = 0xD5;
pub const VERSION: u8 = 1;
pub const HEADER_SIZE: usize = 12;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Encoding {
    Raw = 0,
    Rle = 1,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RectHeader {
    pub encoding: Encoding,
    pub x: u16,
    pub y: u16,
    pub width: u16,
    pub height: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecodeError {
    TooShort,
    BadMagic,
    UnsupportedVersion(u8),
    UnknownEncoding(u8),
    PayloadMismatch,
}

impl RectHeader {
    #[must_use]
    pub fn encode(&self) -> [u8; HEADER_SIZE] {
        let mut h = [0u8; HEADER_SIZE];
        h[0] = MAGIC;
        h[1] = VERSION;
        h[2] = self.encoding as u8;
        h[4..6].copy_from_slice(&self.x.to_le_bytes());
        h[6..8].copy_from_slice(&self.y.to_le_bytes());
        h[8..10].copy_from_slice(&self.width.to_le_bytes());
        h[10..12].copy_from_slice(&self.height.to_le_bytes());
        h
    }

    /// # Errors
    /// Fails on malformed headers.
    pub fn decode(b: &[u8]) -> Result<Self, DecodeError> {
        if b.len() < HEADER_SIZE {
            return Err(DecodeError::TooShort);
        }
        if b[0] != MAGIC {
            return Err(DecodeError::BadMagic);
        }
        if b[1] != VERSION {
            return Err(DecodeError::UnsupportedVersion(b[1]));
        }
        let encoding = match b[2] {
            0 => Encoding::Raw,
            1 => Encoding::Rle,
            e => return Err(DecodeError::UnknownEncoding(e)),
        };
        let u = |i: usize| u16::from_le_bytes([b[i], b[i + 1]]);
        Ok(Self {
            encoding,
            x: u(4),
            y: u(6),
            width: u(8),
            height: u(10),
        })
    }

    #[must_use]
    pub fn pixel_count(&self) -> usize {
        usize::from(self.width) * usize::from(self.height)
    }
}

/// Encode a dirty rectangle, choosing RLE when it is smaller.
#[must_use]
pub fn encode_rect(x: u16, y: u16, width: u16, height: u16, pixels: &[u16]) -> Vec<u8> {
    debug_assert_eq!(pixels.len(), usize::from(width) * usize::from(height));
    let rle = rle_encode(pixels);
    let (encoding, payload_len) = if rle.len() * 4 < pixels.len() * 2 {
        (Encoding::Rle, rle.len() * 4)
    } else {
        (Encoding::Raw, pixels.len() * 2)
    };
    let mut out = Vec::with_capacity(HEADER_SIZE + payload_len);
    out.extend_from_slice(
        &RectHeader {
            encoding,
            x,
            y,
            width,
            height,
        }
        .encode(),
    );
    match encoding {
        Encoding::Raw => pixels
            .iter()
            .for_each(|p| out.extend_from_slice(&p.to_le_bytes())),
        Encoding::Rle => rle.iter().for_each(|(n, p)| {
            out.extend_from_slice(&n.to_le_bytes());
            out.extend_from_slice(&p.to_le_bytes());
        }),
    }
    out
}

/// Decode a message into its header and RGB565 pixels.
///
/// # Errors
/// Fails on malformed messages.
pub fn decode_rect(b: &[u8]) -> Result<(RectHeader, Vec<u16>), DecodeError> {
    let h = RectHeader::decode(b)?;
    let payload = &b[HEADER_SIZE..];
    let mut px = Vec::with_capacity(h.pixel_count());
    match h.encoding {
        Encoding::Raw => px.extend(
            payload
                .as_chunks::<2>()
                .0
                .iter()
                .map(|c| u16::from_le_bytes([c[0], c[1]])),
        ),
        Encoding::Rle => {
            for c in payload.as_chunks::<4>().0 {
                let n = u16::from_le_bytes([c[0], c[1]]);
                let p = u16::from_le_bytes([c[2], c[3]]);
                px.extend(std::iter::repeat_n(p, usize::from(n)));
            }
        }
    }
    if px.len() != h.pixel_count() {
        return Err(DecodeError::PayloadMismatch);
    }
    Ok((h, px))
}

fn rle_encode(pixels: &[u16]) -> Vec<(u16, u16)> {
    let mut runs: Vec<(u16, u16)> = Vec::new();
    for &p in pixels {
        match runs.last_mut() {
            Some((n, q)) if *q == p && *n < u16::MAX => *n += 1,
            _ => runs.push((1, p)),
        }
    }
    runs
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flat_rect_uses_rle() {
        let px = vec![0xF800u16; 240 * 40];
        let msg = encode_rect(0, 10, 240, 40, &px);
        assert!(msg.len() < 32);
        let (h, out) = decode_rect(&msg).unwrap();
        assert_eq!(h.encoding, Encoding::Rle);
        assert_eq!((h.y, h.height), (10, 40));
        assert_eq!(out, px);
    }

    #[test]
    fn noisy_rect_uses_raw() {
        let px: Vec<u16> = (0..64u16).collect();
        let msg = encode_rect(1, 2, 8, 8, &px);
        let (h, out) = decode_rect(&msg).unwrap();
        assert_eq!(h.encoding, Encoding::Raw);
        assert_eq!(out, px);
    }
}
