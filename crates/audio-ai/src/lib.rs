//! Audio analysis -> show control signals.
//!
//! The model does **not** generate laser points. It turns audio into a small set
//! of control signals ([`ShowControl`]) that drive the declarative presets
//! (`show-model::ModSource::Audio`) and cue selection. That keeps the model tiny
//! (tens of kB), deterministic to render, and every output still passes the
//! safety stage. See `docs/ai-audio.md`.
//!
//! Stages:
//! 1. [`FeatureExtractor`]: PCM -> per-hop features (RMS, band energies, spectral flux).
//! 2. [`ControlModel`]: features -> [`ShowControl`]. [`HeuristicModel`] is the
//!    non-ML baseline that ships first; a trained model implements the same trait.
#![no_std]

/// Analysis sample rate (the onboard mic codec is configured to this).
pub const SAMPLE_RATE: u32 = 16_000;
/// Samples per analysis hop (16 ms at 16 kHz).
pub const HOP: usize = 256;
pub const N_BANDS: usize = 8;

/// Features for one hop of audio.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Features {
    pub rms: f32,
    /// Log-spaced band energies, low to high. TODO(phase-4): FFT via `microfft`.
    pub bands: [f32; N_BANDS],
    /// Positive change in energy vs. the previous hop (onset strength).
    pub flux: f32,
}

/// What the show engine consumes, ~60 times per second.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ShowControl {
    /// Overall loudness, smoothed, `0..=1`.
    pub energy: f32,
    pub bass: f32,
    pub mid: f32,
    pub treble: f32,
    /// Decaying onset pulse, `0..=1`.
    pub onset: f32,
    /// Position within the current beat, `0..1` (`None` until tempo is locked).
    pub beat_phase: Option<f32>,
    pub bpm: Option<f32>,
    /// Probability that a new musical section started (drives cue changes).
    pub section_change: f32,
}

pub trait FeatureExtractor {
    /// Feed exactly [`HOP`] mono samples.
    fn process(&mut self, hop: &[i16; HOP]) -> Features;
}

pub trait ControlModel {
    fn infer(&mut self, f: &Features) -> ShowControl;
}

/// Time-domain extractor (RMS + flux). Bands are filled in phase 4.
#[derive(Debug, Default)]
pub struct BasicExtractor {
    prev_rms: f32,
}

impl FeatureExtractor for BasicExtractor {
    fn process(&mut self, hop: &[i16; HOP]) -> Features {
        let sum: f32 = hop
            .iter()
            .map(|&s| {
                let v = f32::from(s) / 32768.0;
                v * v
            })
            .sum();
        let rms = libm::sqrtf(sum / HOP as f32);
        let flux = (rms - self.prev_rms).max(0.0);
        self.prev_rms = rms;
        Features {
            rms,
            bands: [0.0; N_BANDS],
            flux,
        }
    }
}

/// Non-ML baseline: envelope follower + adaptive onset threshold.
#[derive(Debug)]
pub struct HeuristicModel {
    energy: f32,
    onset: f32,
    flux_avg: f32,
    peak: f32,
}

impl Default for HeuristicModel {
    fn default() -> Self {
        Self {
            energy: 0.0,
            onset: 0.0,
            flux_avg: 0.0,
            peak: 1e-3,
        }
    }
}

impl ControlModel for HeuristicModel {
    fn infer(&mut self, f: &Features) -> ShowControl {
        // Automatic gain: track a slowly decaying peak.
        self.peak = (self.peak * 0.999).max(f.rms).max(1e-3);
        let level = (f.rms / self.peak).clamp(0.0, 1.0);
        self.energy += (level - self.energy) * 0.2;

        self.flux_avg += (f.flux - self.flux_avg) * 0.05;
        self.onset *= 0.85;
        if f.flux > self.flux_avg * 2.5 && f.flux > 0.01 {
            self.onset = 1.0;
        }
        ShowControl {
            energy: self.energy,
            onset: self.onset,
            ..ShowControl::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn silence_then_hit_triggers_onset() {
        let mut ex = BasicExtractor::default();
        let mut m = HeuristicModel::default();
        let silent = [0i16; HOP];
        for _ in 0..20 {
            let c = m.infer(&ex.process(&silent));
            assert!(c.onset < 0.5);
        }
        let loud = [16_000i16; HOP];
        let c = m.infer(&ex.process(&loud));
        assert!((c.onset - 1.0).abs() < f32::EPSILON);
        assert!(c.energy > 0.0);
    }
}
