//! Single-slot "latest frame" mailbox between the renderer and streamers.

use std::sync::{Arc, Mutex};

use laser_core::Point;

/// The renderer replaces the frame; streamers take a cheap `Arc` clone when
/// they reach the end of their current loop. Never blocks for long: the lock
/// is held only to swap/clone an `Arc`.
#[derive(Debug, Clone, Default)]
pub struct FrameMailbox {
    slot: Arc<Mutex<(u64, Arc<Vec<Point>>)>>,
}

impl FrameMailbox {
    pub fn publish(&self, points: Vec<Point>) {
        let mut s = self.slot.lock().expect("mailbox lock");
        s.0 += 1;
        s.1 = Arc::new(points);
    }

    /// `(sequence number, frame)`.
    #[must_use]
    pub fn latest(&self) -> (u64, Arc<Vec<Point>>) {
        let s = self.slot.lock().expect("mailbox lock");
        (s.0, Arc::clone(&s.1))
    }
}
