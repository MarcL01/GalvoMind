//! The show file format.
//!
//! This is the contract between the device (player), the web editor and any
//! LLM generating shows. It is deliberately **declarative**: presets describe
//! generators + modulation, not raw point lists, so shows are small, editable
//! and safe to accept from an LLM (everything still passes the safety stage).
//!
//! Versioning: bump [`FORMAT_VERSION`] on breaking changes and add a migration.

#[cfg(feature = "schema")]
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

pub const FORMAT_VERSION: u32 = 1;

macro_rules! model {
    ($($item:item)*) => {$(
        #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
        #[cfg_attr(feature = "schema", derive(JsonSchema))]
        $item
    )*};
}

model! {
    /// A complete show: a timeline of cues.
    pub struct Show {
        pub format_version: u32,
        pub id: String,
        pub name: String,
        /// Tempo used when cue times are given in beats.
        #[serde(default)]
        pub bpm: Option<f32>,
        pub cues: Vec<Cue>,
    }

    /// Plays a preset from `start` for `duration`.
    pub struct Cue {
        pub start: TimeRef,
        pub duration: TimeRef,
        pub preset: String,
        #[serde(default)]
        pub transition: Transition,
    }

    /// Time in seconds or beats.
    #[serde(tag = "unit", content = "value", rename_all = "snake_case")]
    pub enum TimeRef {
        Seconds(f32),
        Beats(f32),
    }

    #[serde(tag = "type", rename_all = "snake_case")]
    #[derive(Default)]
    pub enum Transition {
        #[default]
        Cut,
        Crossfade { seconds: f32 },
    }

    /// A reusable look made of stacked layers.
    pub struct Preset {
        pub id: String,
        pub name: String,
        pub layers: Vec<Layer>,
    }

    pub struct Layer {
        pub generator: Generator,
        pub color: ColorSource,
        #[serde(default)]
        pub transform: TransformParams,
        #[serde(default)]
        pub modulations: Vec<Modulation>,
    }

    /// Procedural shape generators. All sizes are in normalised units (-1..1 space).
    #[serde(tag = "type", rename_all = "snake_case")]
    pub enum Generator {
        Circle { radius: f32 },
        Polygon { sides: u8, radius: f32 },
        Line { from: [f32; 2], to: [f32; 2] },
        Lissajous { a: f32, b: f32, delta: f32, size: f32 },
        Spiral { turns: f32, size: f32 },
        Text { text: String, height: f32 },
        /// Clip imported from an ILDA file stored on the device.
        IldaClip { asset: String, fps: f32 },
    }

    #[serde(tag = "type", rename_all = "snake_case")]
    pub enum ColorSource {
        Solid { rgb: [f32; 3] },
        /// Hue cycles along the path and over time.
        Rainbow { speed: f32 },
        Palette { colors: Vec<[f32; 3]>, speed: f32 },
    }

    pub struct TransformParams {
        pub offset: [f32; 2],
        pub scale: [f32; 2],
        /// Degrees.
        pub rotation: f32,
        /// Degrees per second.
        pub spin: f32,
    }

    /// Binds a modulation source to a parameter.
    pub struct Modulation {
        pub target: ModTarget,
        pub source: ModSource,
        /// Scale of the effect; sign inverts it.
        pub amount: f32,
    }

    #[serde(rename_all = "snake_case")]
    pub enum ModTarget {
        Scale,
        Rotation,
        Brightness,
        Hue,
        OffsetX,
        OffsetY,
    }

    #[serde(tag = "type", rename_all = "snake_case")]
    pub enum ModSource {
        Lfo { shape: LfoShape, hz: f32 },
        /// Live audio analysis / AI output (see `audio-ai`).
        Audio { feature: AudioFeature },
    }

    #[serde(rename_all = "snake_case")]
    pub enum LfoShape {
        Sine,
        Triangle,
        Saw,
        Square,
    }

    #[serde(rename_all = "snake_case")]
    pub enum AudioFeature {
        Energy,
        Bass,
        Mid,
        Treble,
        /// 1.0 on a detected onset, decaying.
        Onset,
        /// 0..1 phase within the current beat.
        BeatPhase,
    }
}

impl Default for TransformParams {
    fn default() -> Self {
        Self {
            offset: [0.0; 2],
            scale: [1.0; 2],
            rotation: 0.0,
            spin: 0.0,
        }
    }
}

/// JSON Schema for [`Show`] (handed to LLMs as a tool input schema).
#[cfg(feature = "schema")]
#[must_use]
pub fn show_schema() -> schemars::Schema {
    schemars::schema_for!(Show)
}

/// JSON Schema for [`Preset`].
#[cfg(feature = "schema")]
#[must_use]
pub fn preset_schema() -> schemars::Schema {
    schemars::schema_for!(Preset)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn example_preset() -> Preset {
        Preset {
            id: "pulse-circle".into(),
            name: "Pulse circle".into(),
            layers: vec![Layer {
                generator: Generator::Circle { radius: 0.5 },
                color: ColorSource::Rainbow { speed: 0.2 },
                transform: TransformParams::default(),
                modulations: vec![Modulation {
                    target: ModTarget::Scale,
                    source: ModSource::Audio {
                        feature: AudioFeature::Bass,
                    },
                    amount: 0.4,
                }],
            }],
        }
    }

    #[test]
    fn preset_json_roundtrip() {
        let p = example_preset();
        let json = serde_json::to_string_pretty(&p).unwrap();
        assert!(json.contains("\"type\": \"circle\""));
        assert_eq!(serde_json::from_str::<Preset>(&json).unwrap(), p);
    }

    #[cfg(feature = "schema")]
    #[test]
    fn schema_generates() {
        let s = serde_json::to_string(&show_schema()).unwrap();
        assert!(s.contains("cues"));
    }
}
