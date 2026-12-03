//! Per-projector colour calibration.

use crate::Point;

/// Compensates for diode thresholds and channel imbalance.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ColorCalibration {
    /// Per-channel gain applied after the master brightness.
    pub gain: [f32; 3],
    /// Many diodes emit nothing below a threshold; a lit channel is mapped to `min_on..=1`.
    pub min_on: [f32; 3],
    /// Master brightness `0..=1`.
    pub master: f32,
}

impl Default for ColorCalibration {
    fn default() -> Self {
        Self {
            gain: [1.0; 3],
            min_on: [0.0; 3],
            master: 1.0,
        }
    }
}

impl ColorCalibration {
    #[must_use]
    pub fn apply(&self, p: Point) -> Point {
        let ch = |v: f32, i: usize| {
            let v = (v * self.master * self.gain[i]).clamp(0.0, 1.0);
            if v <= 0.0 {
                0.0
            } else {
                self.min_on[i] + v * (1.0 - self.min_on[i])
            }
        };
        Point {
            r: ch(p.r, 0),
            g: ch(p.g, 1),
            b: ch(p.b, 2),
            ..p
        }
    }
}
