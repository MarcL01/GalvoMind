//! Turn a [`Frame`] of separate paths into one continuous point stream.
//!
//! Galvos cannot jump instantly, so between paths we:
//! 1. dwell (repeat) the last lit point so the corner is drawn fully,
//! 2. blank and travel in small steps to the next path,
//! 3. dwell blanked at the start before turning the laser back on.
//!
//! TODO(phase-2): path ordering (nearest-neighbour / 2-opt) and corner dwell
//! based on angle, as described in docs/architecture.md.

use alloc::vec::Vec;

use crate::{Frame, Point};

/// Tunables for blanking. Defaults are conservative for ~30 kpps galvos.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BlankingConfig {
    /// Max distance (normalised units) between consecutive blanked travel points.
    pub max_travel_step: f32,
    /// Repeats of the last lit point before blanking.
    pub end_dwell: usize,
    /// Repeats of the first point (blanked) before lighting.
    pub start_dwell: usize,
}

impl Default for BlankingConfig {
    fn default() -> Self {
        Self {
            max_travel_step: 0.1,
            end_dwell: 4,
            start_dwell: 4,
        }
    }
}

/// Flatten a frame into a closed loop of points suitable for repeated playback.
#[must_use]
pub fn join(frame: &Frame, cfg: &BlankingConfig) -> Vec<Point> {
    let mut out: Vec<Point> = Vec::new();
    let paths: Vec<_> = frame
        .paths
        .iter()
        .filter(|p| !p.points.is_empty())
        .collect();
    if paths.is_empty() {
        return out;
    }
    for path in &paths {
        let first = path.points[0];
        if let Some(prev) = out.last().copied() {
            travel(&mut out, prev, first, cfg);
        }
        for _ in 0..cfg.start_dwell {
            out.push(Point::blank(first.x, first.y));
        }
        out.extend_from_slice(&path.points);
        if path.closed {
            out.push(first);
        }
        let exit = *out.last().expect("non-empty");
        for _ in 0..cfg.end_dwell {
            out.push(exit);
        }
    }
    // Travel back to the start so the loop is seamless when repeated.
    let (last, start) = (*out.last().expect("non-empty"), paths[0].points[0]);
    travel(&mut out, last, start, cfg);
    out
}

fn travel(out: &mut Vec<Point>, from: Point, to: Point, cfg: &BlankingConfig) {
    let d = from.distance(&to);
    let steps = libm::ceilf(d / cfg.max_travel_step.max(1e-4)) as usize;
    out.push(Point::blank(from.x, from.y));
    for i in 1..=steps {
        let p = from.lerp(&to, i as f32 / steps as f32);
        out.push(Point::blank(p.x, p.y));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Path;
    use alloc::vec;

    #[test]
    fn travel_between_paths_is_blank_and_bounded() {
        let a = Path::new(vec![Point::new(-0.5, 0.0, 1.0, 0.0, 0.0)], false);
        let b = Path::new(vec![Point::new(0.5, 0.0, 0.0, 1.0, 0.0)], false);
        let cfg = BlankingConfig::default();
        let pts = join(&Frame::new(vec![a, b]), &cfg);
        // Every consecutive blank pair is within the travel step.
        for w in pts.windows(2) {
            if w[0].is_blank() && w[1].is_blank() {
                assert!(w[0].distance(&w[1]) <= cfg.max_travel_step + 1e-5);
            }
        }
        assert!(pts.iter().any(|p| p.g > 0.0));
    }

    #[test]
    fn empty_frame_is_empty() {
        assert_eq!(
            join(&Frame::default(), &BlankingConfig::default()),
            Vec::new()
        );
    }
}
