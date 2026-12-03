//! 2D affine transforms (projector positioning, keystone is TODO).

use crate::Point;

/// Row-major 2x3 affine matrix: `[a b tx; c d ty]`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Affine2 {
    pub m: [[f32; 3]; 2],
}

impl Default for Affine2 {
    fn default() -> Self {
        Self::IDENTITY
    }
}

impl Affine2 {
    pub const IDENTITY: Self = Self {
        m: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
    };

    #[must_use]
    pub fn scale(sx: f32, sy: f32) -> Self {
        Self {
            m: [[sx, 0.0, 0.0], [0.0, sy, 0.0]],
        }
    }

    #[must_use]
    pub fn translate(tx: f32, ty: f32) -> Self {
        Self {
            m: [[1.0, 0.0, tx], [0.0, 1.0, ty]],
        }
    }

    /// Rotation counter-clockwise by `radians`.
    #[must_use]
    pub fn rotate(radians: f32) -> Self {
        let (s, c) = (libm::sinf(radians), libm::cosf(radians));
        Self {
            m: [[c, -s, 0.0], [s, c, 0.0]],
        }
    }

    /// `self ∘ other` – apply `other` first, then `self`.
    #[must_use]
    pub fn then(self, after: Self) -> Self {
        let (a, b) = (after.m, self.m);
        let mut m = [[0.0; 3]; 2];
        for (r, row) in m.iter_mut().enumerate() {
            row[0] = a[r][0] * b[0][0] + a[r][1] * b[1][0];
            row[1] = a[r][0] * b[0][1] + a[r][1] * b[1][1];
            row[2] = a[r][0] * b[0][2] + a[r][1] * b[1][2] + a[r][2];
        }
        Self { m }
    }

    #[must_use]
    pub fn apply(&self, p: Point) -> Point {
        let m = &self.m;
        Point {
            x: m[0][0] * p.x + m[0][1] * p.y + m[0][2],
            y: m[1][0] * p.x + m[1][1] * p.y + m[1][2],
            ..p
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compose_scale_then_translate() {
        let t = Affine2::scale(0.5, 0.5).then(Affine2::translate(0.25, 0.0));
        let p = t.apply(Point::new(1.0, 1.0, 1.0, 1.0, 1.0));
        assert!((p.x - 0.75).abs() < 1e-6 && (p.y - 0.5).abs() < 1e-6);
    }
}
