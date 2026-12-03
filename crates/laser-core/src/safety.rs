//! Last software stage before the DAC. **Not** a substitute for a hardware
//! interlock / e-stop or a proper audience-scanning risk assessment.
//! See `docs/laser-safety.md`.

use alloc::vec::Vec;

use crate::Point;

/// Axis-aligned rectangle in normalised coordinates.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub min_x: f32,
    pub min_y: f32,
    pub max_x: f32,
    pub max_y: f32,
}

impl Rect {
    pub const FULL: Self = Self {
        min_x: -1.0,
        min_y: -1.0,
        max_x: 1.0,
        max_y: 1.0,
    };

    #[must_use]
    pub fn contains(&self, p: &Point) -> bool {
        (self.min_x..=self.max_x).contains(&p.x) && (self.min_y..=self.max_y).contains(&p.y)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SafetyConfig {
    /// Hard cap on any colour channel, applied after everything else.
    pub max_brightness: f32,
    /// Output is clamped to this area (projection window).
    pub bounds: Rect,
    /// Lit points inside any of these are blanked (e.g. audience / camera zones).
    pub blank_zones: Vec<Rect>,
    /// If all lit points of a frame fit in a square this small, the frame is
    /// treated as a static/near-static beam and fully blanked.
    pub min_lit_extent: f32,
}

impl Default for SafetyConfig {
    fn default() -> Self {
        Self {
            max_brightness: 1.0,
            bounds: Rect::FULL,
            blank_zones: Vec::new(),
            min_lit_extent: 0.02,
        }
    }
}

/// What the safety stage did to a frame (surfaced in the UI / logs).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SafetyReport {
    pub clamped_points: usize,
    pub zone_blanked_points: usize,
    pub static_beam_blanked: bool,
}

/// Apply the safety rules in place.
pub fn apply(points: &mut [Point], cfg: &SafetyConfig) -> SafetyReport {
    let mut report = SafetyReport::default();
    let b = cfg.bounds;
    let (mut lo_x, mut lo_y, mut hi_x, mut hi_y) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    let mut any_lit = false;

    for p in points.iter_mut() {
        if !b.contains(p) {
            p.x = p.x.clamp(b.min_x, b.max_x);
            p.y = p.y.clamp(b.min_y, b.max_y);
            report.clamped_points += 1;
        }
        if !p.is_blank() && cfg.blank_zones.iter().any(|z| z.contains(p)) {
            *p = Point::blank(p.x, p.y);
            report.zone_blanked_points += 1;
        }
        p.r = p.r.min(cfg.max_brightness);
        p.g = p.g.min(cfg.max_brightness);
        p.b = p.b.min(cfg.max_brightness);
        if !p.is_blank() {
            any_lit = true;
            lo_x = lo_x.min(p.x);
            hi_x = hi_x.max(p.x);
            lo_y = lo_y.min(p.y);
            hi_y = hi_y.max(p.y);
        }
    }

    if any_lit && (hi_x - lo_x).max(hi_y - lo_y) < cfg.min_lit_extent {
        for p in points.iter_mut() {
            *p = Point::blank(p.x, p.y);
        }
        report.static_beam_blanked = true;
    }
    report
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    #[test]
    fn static_beam_is_blanked() {
        let mut pts = vec![Point::new(0.0, 0.0, 1.0, 1.0, 1.0); 100];
        let r = apply(&mut pts, &SafetyConfig::default());
        assert!(r.static_beam_blanked);
        assert!(pts.iter().all(Point::is_blank));
    }

    #[test]
    fn zones_and_brightness() {
        let cfg = SafetyConfig {
            max_brightness: 0.5,
            blank_zones: vec![Rect {
                min_x: -1.0,
                min_y: -1.0,
                max_x: 1.0,
                max_y: -0.5,
            }],
            ..SafetyConfig::default()
        };
        let mut pts = vec![
            Point::new(-0.5, 0.5, 1.0, 0.0, 0.0),
            Point::new(0.5, -0.9, 1.0, 0.0, 0.0),
            Point::new(0.5, 0.5, 0.0, 1.0, 0.0),
        ];
        let r = apply(&mut pts, &cfg);
        assert_eq!(r.zone_blanked_points, 1);
        assert!(pts[1].is_blank());
        assert!((pts[0].r - 0.5).abs() < f32::EPSILON);
    }

    #[test]
    fn out_of_bounds_is_clamped() {
        let cfg = SafetyConfig {
            bounds: Rect {
                min_x: -0.5,
                min_y: -0.5,
                max_x: 0.5,
                max_y: 0.5,
            },
            ..SafetyConfig::default()
        };
        let mut pts = vec![
            Point::new(0.9, 0.0, 1.0, 0.0, 0.0),
            Point::new(-0.9, 0.0, 1.0, 0.0, 0.0),
        ];
        let r = apply(&mut pts, &cfg);
        assert_eq!(r.clamped_points, 2);
        assert!((pts[0].x - 0.5).abs() < f32::EPSILON);
    }
}
