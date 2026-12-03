//! Frames and paths.

use alloc::vec::Vec;

use crate::Point;

/// A continuous lit (or partially lit) stroke.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Path {
    pub points: Vec<Point>,
    /// If true the last point connects back to the first.
    pub closed: bool,
}

impl Path {
    #[must_use]
    pub fn new(points: Vec<Point>, closed: bool) -> Self {
        Self { points, closed }
    }

    #[must_use]
    pub fn first(&self) -> Option<&Point> {
        self.points.first()
    }

    /// The point the beam is at when the path ends.
    #[must_use]
    pub fn exit(&self) -> Option<&Point> {
        if self.closed {
            self.points.first()
        } else {
            self.points.last()
        }
    }
}

/// One drawable image, before blanking/optimisation.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Frame {
    pub paths: Vec<Path>,
}

impl Frame {
    #[must_use]
    pub fn new(paths: Vec<Path>) -> Self {
        Self { paths }
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.paths.iter().all(|p| p.points.is_empty())
    }
}
