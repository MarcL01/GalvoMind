//! Audio input -> `audio_ai` -> engine (core 1, below the streamers).
//!
//! The board has an onboard MEMS mic and a codec (ES8311 per Waveshare's
//! examples; VERIFY) on I2S. Line-in for a DJ mixer would need an external
//! I2S ADC (e.g. PCM1808) on the 40-pin header; see docs/hardware.md.
//!
//! TODO(phase-4): I2S RX at 16 kHz mono (DMA), codec init over I2C, hop
//! buffering, `HeuristicModel` first, trained model later.

use audio_ai::{BasicExtractor, ControlModel, FeatureExtractor, HOP, HeuristicModel};
use esp_idf_svc::hal::cpu::Core;

pub fn start(engine: &engine::EngineHandle) -> anyhow::Result<()> {
    let engine = engine.clone();
    crate::tasks::spawn_on(Core::Core1, 10, 16 * 1024, c"audio", move || {
        let mut extractor = BasicExtractor::default();
        let mut model = HeuristicModel::default();
        let hop = [0i16; HOP];
        loop {
            // TODO: replace with a blocking I2S read of HOP samples.
            std::thread::sleep(std::time::Duration::from_millis(16));
            let controls = model.infer(&extractor.process(&hop));
            engine.send(engine::Command::Audio(controls));
        }
    })
}
