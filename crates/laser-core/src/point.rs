//! The normalised point type used everywhere above the DAC driver.

/// A single laser point in normalised space.
///
/// * `x`, `y` in `-1.0..=1.0` (the full projection area; `+y` is up).
/// * `r`, `g`, `b` in `0.0..=1.0`. All zero means *blanked* (laser off).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Point {
    pub x: f32,
    pub y: f32,
    pub r: f32,
    pub g: f32,
    pub b: f32,
}

impl Point {
    #[must_use]
    pub const fn new(x: f32, y: f32, r: f32, g: f32, b: f32) -> Self {
        Self { x, y, r, g, b }
    }

    #[must_use]
    pub const fn blank(x: f32, y: f32) -> Self {
        Self {
            x,
            y,
            r: 0.0,
            g: 0.0,
            b: 0.0,
        }
    }

    #[must_use]
    pub fn is_blank(&self) -> bool {
        self.r <= 0.0 && self.g <= 0.0 && self.b <= 0.0
    }

    #[must_use]
    pub fn with_color(self, r: f32, g: f32, b: f32) -> Self {
        Self { r, g, b, ..self }
    }

    #[must_use]
    pub fn distance(&self, other: &Self) -> f32 {
        libm::hypotf(other.x - self.x, other.y - self.y)
    }

    /// Linear interpolation of position and colour.
    #[must_use]
    pub fn lerp(&self, other: &Self, t: f32) -> Self {
        let l = |a: f32, b: f32| a + (b - a) * t;
        Self {
            x: l(self.x, other.x),
            y: l(self.y, other.y),
            r: l(self.r, other.r),
            g: l(self.g, other.g),
            b: l(self.b, other.b),
        }
    }

    /// Map a normalised coordinate to the signed 16-bit DAC range.
    #[must_use]
    pub fn coord_to_i16(v: f32) -> i16 {
        (v.clamp(-1.0, 1.0) * f32::from(i16::MAX)) as i16
    }

    /// Map a normalised colour channel to the 16-bit DAC range.
    #[must_use]
    pub fn channel_to_u16(v: f32) -> u16 {
        (v.clamp(0.0, 1.0) * f32::from(u16::MAX)) as u16
    }
}
