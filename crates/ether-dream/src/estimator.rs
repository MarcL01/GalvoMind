//! Estimate how full the DAC's buffer is between status updates.
//!
//! The streamer keeps the DAC buffer at a fixed *latency target* (e.g. 30 ms
//! of points). Too low and a Wi-Fi/web hiccup on the other core causes an
//! underflow; too high and audio-reactive content lags behind the music.

/// Pure-arithmetic estimator; the caller supplies elapsed time.
#[derive(Debug, Clone, Copy)]
pub struct BufferEstimator {
    capacity: u16,
    fullness_at_status: u16,
    sent_since_status: u32,
    point_rate: u32,
    playing: bool,
}

impl BufferEstimator {
    #[must_use]
    pub fn new(capacity: u16) -> Self {
        Self {
            capacity,
            fullness_at_status: 0,
            sent_since_status: 0,
            point_rate: 0,
            playing: false,
        }
    }

    /// Record a fresh status from the DAC (resets the dead-reckoning window).
    pub fn on_status(&mut self, status: &crate::DacStatus) {
        self.fullness_at_status = status.buffer_fullness;
        self.point_rate = status.point_rate;
        self.playing = status.playback_state == crate::PlaybackState::Playing;
        self.sent_since_status = 0;
    }

    /// Record points written since the last status.
    pub fn on_sent(&mut self, n: usize) {
        self.sent_since_status = self.sent_since_status.saturating_add(n as u32);
    }

    /// Estimated fullness `micros_since_status` after the last status.
    #[must_use]
    pub fn estimated_fullness(&self, micros_since_status: u64) -> u32 {
        let consumed = if self.playing {
            (u64::from(self.point_rate) * micros_since_status / 1_000_000) as u32
        } else {
            0
        };
        (u32::from(self.fullness_at_status) + self.sent_since_status).saturating_sub(consumed)
    }

    /// How many points to send now to reach `target_points` in the buffer.
    #[must_use]
    pub fn points_wanted(&self, target_points: u16, micros_since_status: u64) -> u16 {
        let target = u32::from(target_points.min(self.capacity.saturating_sub(1)));
        target.saturating_sub(self.estimated_fullness(micros_since_status)) as u16
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{DacStatus, LightEngineState, PlaybackState};

    fn status(fullness: u16, rate: u32, playing: bool) -> DacStatus {
        DacStatus {
            protocol: 0,
            light_engine_state: LightEngineState::Ready,
            playback_state: if playing {
                PlaybackState::Playing
            } else {
                PlaybackState::Prepared
            },
            source: 0,
            light_engine_flags: 0,
            playback_flags: 0,
            source_flags: 0,
            buffer_fullness: fullness,
            point_rate: rate,
            point_count: 0,
        }
    }

    #[test]
    fn drains_while_playing() {
        let mut e = BufferEstimator::new(1800);
        e.on_status(&status(1000, 30_000, true));
        // 10 ms at 30 kpps = 300 points consumed.
        assert_eq!(e.estimated_fullness(10_000), 700);
        assert_eq!(e.points_wanted(900, 10_000), 200);
        e.on_sent(200);
        assert_eq!(e.points_wanted(900, 10_000), 0);
    }

    #[test]
    fn never_exceeds_capacity() {
        let mut e = BufferEstimator::new(1800);
        e.on_status(&status(0, 30_000, false));
        assert_eq!(e.points_wanted(5000, 0), 1799);
    }
}
