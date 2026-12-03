//! Turns declarative [`show_model::Preset`]s into [`laser_core::Frame`]s.
//!
//! Runs on the device (real output) and in the browser via WASM (editor
//! preview), so what you design is exactly what the projector draws.
//!
//! TODO(phase-3): text (Hershey/single-stroke font), ILDA clips, cue timeline
//! playback with transitions, adaptive point budgets per DAC.

use core::f32::consts::TAU;

use audio_ai::ShowControl;
use laser_core::transform::Affine2;
use laser_core::{Frame, Path, Point};
use show_model::{
    AudioFeature, ColorSource, Generator, Layer, LfoShape, ModSource, ModTarget, Preset,
};

/// Points per closed shape. Real budget comes from the DAC point rate / fps.
const SHAPE_POINTS: usize = 120;

/// Render a preset at time `t` (seconds) with the current audio controls.
#[must_use]
pub fn render(preset: &Preset, t: f32, audio: &ShowControl) -> Frame {
    Frame::new(
        preset
            .layers
            .iter()
            .filter_map(|l| render_layer(l, t, audio))
            .collect(),
    )
}

#[derive(Default)]
struct Mods {
    scale: f32,
    rotation: f32,
    brightness: f32,
    hue: f32,
    offset: [f32; 2],
}

fn source_value(src: &ModSource, t: f32, a: &ShowControl) -> f32 {
    match src {
        ModSource::Lfo { shape, hz } => {
            let ph = (t * hz).fract();
            match shape {
                LfoShape::Sine => libm::sinf(ph * TAU),
                LfoShape::Triangle => 1.0 - 4.0 * (ph - 0.5).abs(),
                LfoShape::Saw => ph * 2.0 - 1.0,
                LfoShape::Square => {
                    if ph < 0.5 {
                        1.0
                    } else {
                        -1.0
                    }
                }
            }
        }
        ModSource::Audio { feature } => match feature {
            AudioFeature::Energy => a.energy,
            AudioFeature::Bass => a.bass,
            AudioFeature::Mid => a.mid,
            AudioFeature::Treble => a.treble,
            AudioFeature::Onset => a.onset,
            AudioFeature::BeatPhase => a.beat_phase.unwrap_or(0.0),
        },
    }
}

fn render_layer(layer: &Layer, t: f32, audio: &ShowControl) -> Option<Path> {
    let mut m = Mods::default();
    for md in &layer.modulations {
        let v = source_value(&md.source, t, audio) * md.amount;
        match md.target {
            ModTarget::Scale => m.scale += v,
            ModTarget::Rotation => m.rotation += v,
            ModTarget::Brightness => m.brightness += v,
            ModTarget::Hue => m.hue += v,
            ModTarget::OffsetX => m.offset[0] += v,
            ModTarget::OffsetY => m.offset[1] += v,
        }
    }

    let (pts, closed) = shape(&layer.generator)?;
    let tr = &layer.transform;
    let rot = (tr.rotation + tr.spin * t).to_radians() + m.rotation * TAU;
    let xf = Affine2::scale(tr.scale[0] * (1.0 + m.scale), tr.scale[1] * (1.0 + m.scale))
        .then(Affine2::rotate(rot))
        .then(Affine2::translate(
            tr.offset[0] + m.offset[0],
            tr.offset[1] + m.offset[1],
        ));
    let bright = (1.0 + m.brightness).clamp(0.0, 1.0);
    let n = pts.len().max(1) as f32;

    let points = pts
        .into_iter()
        .enumerate()
        .map(|(i, (x, y))| {
            let [r, g, b] = color(&layer.color, i as f32 / n, t, m.hue);
            xf.apply(Point::new(x, y, r * bright, g * bright, b * bright))
        })
        .collect();
    Some(Path::new(points, closed))
}

fn shape(g: &Generator) -> Option<(Vec<(f32, f32)>, bool)> {
    let ring = |n: usize, f: &dyn Fn(f32) -> (f32, f32)| {
        (0..n).map(|i| f(i as f32 / n as f32)).collect::<Vec<_>>()
    };
    Some(match g {
        Generator::Circle { radius } => (
            ring(SHAPE_POINTS, &|u| {
                (radius * libm::cosf(u * TAU), radius * libm::sinf(u * TAU))
            }),
            true,
        ),
        Generator::Polygon { sides, radius } => {
            let sides = usize::from((*sides).max(3));
            let per = (SHAPE_POINTS / sides).max(2);
            let corner = |k: usize| {
                let a = k as f32 / sides as f32 * TAU;
                (radius * libm::cosf(a), radius * libm::sinf(a))
            };
            let mut v = Vec::with_capacity(sides * per);
            for k in 0..sides {
                let (a, b) = (corner(k), corner(k + 1));
                for j in 0..per {
                    let s = j as f32 / per as f32;
                    v.push((a.0 + (b.0 - a.0) * s, a.1 + (b.1 - a.1) * s));
                }
            }
            (v, true)
        }
        Generator::Line { from, to } => {
            let n = SHAPE_POINTS / 2;
            (
                (0..=n)
                    .map(|i| {
                        let s = i as f32 / n as f32;
                        (
                            from[0] + (to[0] - from[0]) * s,
                            from[1] + (to[1] - from[1]) * s,
                        )
                    })
                    .collect(),
                false,
            )
        }
        Generator::Lissajous { a, b, delta, size } => (
            ring(SHAPE_POINTS * 2, &|u| {
                (
                    size * libm::sinf(a * u * TAU + delta),
                    size * libm::sinf(b * u * TAU),
                )
            }),
            true,
        ),
        Generator::Spiral { turns, size } => {
            let n = SHAPE_POINTS * 2;
            (
                (0..n)
                    .map(|i| {
                        let u = i as f32 / n as f32;
                        let a = u * turns * TAU;
                        (size * u * libm::cosf(a), size * u * libm::sinf(a))
                    })
                    .collect(),
                false,
            )
        }
        Generator::Text { .. } | Generator::IldaClip { .. } => return None,
    })
}

fn color(c: &ColorSource, along: f32, t: f32, hue_shift: f32) -> [f32; 3] {
    match c {
        ColorSource::Solid { rgb } => shift_hue(*rgb, hue_shift),
        ColorSource::Rainbow { speed } => hsv((along + t * speed + hue_shift).rem_euclid(1.0)),
        ColorSource::Palette { colors, speed } => {
            if colors.is_empty() {
                return [0.0; 3];
            }
            let idx = ((along + t * speed).rem_euclid(1.0) * colors.len() as f32) as usize;
            shift_hue(colors[idx.min(colors.len() - 1)], hue_shift)
        }
    }
}

fn shift_hue(rgb: [f32; 3], shift: f32) -> [f32; 3] {
    if shift == 0.0 {
        return rgb;
    }
    // Cheap rotation around the grey axis.
    let a = shift * TAU;
    let (s, c) = (libm::sinf(a), libm::cosf(a));
    let k = (1.0 - c) / 3.0;
    let q = libm::sqrtf(1.0 / 3.0) * s;
    let [r, g, b] = rgb;
    [
        (r * (c + k) + g * (k - q) + b * (k + q)).clamp(0.0, 1.0),
        (r * (k + q) + g * (c + k) + b * (k - q)).clamp(0.0, 1.0),
        (r * (k - q) + g * (k + q) + b * (c + k)).clamp(0.0, 1.0),
    ]
}

/// HSV -> RGB with full saturation and value.
fn hsv(h: f32) -> [f32; 3] {
    let f = |n: f32| {
        let k = (n + h * 6.0).rem_euclid(6.0);
        1.0 - k.min(4.0 - k).clamp(0.0, 1.0)
    };
    [f(5.0), f(3.0), f(1.0)]
}

#[cfg(test)]
mod tests {
    use super::*;
    use show_model::TransformParams;

    #[test]
    fn circle_renders_in_bounds() {
        let p = Preset {
            id: "c".into(),
            name: "c".into(),
            layers: vec![Layer {
                generator: Generator::Circle { radius: 0.5 },
                color: ColorSource::Rainbow { speed: 1.0 },
                transform: TransformParams::default(),
                modulations: vec![],
            }],
        };
        let f = render(&p, 0.3, &ShowControl::default());
        assert_eq!(f.paths.len(), 1);
        assert!(
            f.paths[0]
                .points
                .iter()
                .all(|pt| pt.x.abs() <= 0.5001 && pt.y.abs() <= 0.5001)
        );
        assert!(f.paths[0].points.iter().all(|pt| !pt.is_blank()));
    }

    #[test]
    fn hsv_primaries() {
        let close = |a: [f32; 3], b: [f32; 3]| a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-4);
        assert!(close(hsv(0.0), [1.0, 0.0, 0.0]), "{:?}", hsv(0.0));
        assert!(
            close(hsv(1.0 / 3.0), [0.0, 1.0, 0.0]),
            "{:?}",
            hsv(1.0 / 3.0)
        );
        assert!(
            close(hsv(2.0 / 3.0), [0.0, 0.0, 1.0]),
            "{:?}",
            hsv(2.0 / 3.0)
        );
    }
}

/// Built-in demo presets (used until the preset library is on the device).
pub mod demo {
    use show_model::{
        AudioFeature, ColorSource, Generator, Layer, LfoShape, ModSource, ModTarget, Modulation,
        Preset, TransformParams,
    };

    fn layer(
        generator: Generator,
        color: ColorSource,
        spin: f32,
        modulations: Vec<Modulation>,
    ) -> Layer {
        Layer {
            generator,
            color,
            transform: TransformParams {
                spin,
                ..TransformParams::default()
            },
            modulations,
        }
    }

    fn preset(id: &str, name: &str, layers: Vec<Layer>) -> Preset {
        Preset {
            id: id.into(),
            name: name.into(),
            layers,
        }
    }

    #[must_use]
    pub fn presets() -> Vec<Preset> {
        vec![
            preset(
                "rainbow-circle",
                "Rainbow circle",
                vec![layer(
                    Generator::Circle { radius: 0.6 },
                    ColorSource::Rainbow { speed: 0.3 },
                    0.0,
                    vec![Modulation {
                        target: ModTarget::Scale,
                        source: ModSource::Lfo {
                            shape: LfoShape::Sine,
                            hz: 0.5,
                        },
                        amount: 0.15,
                    }],
                )],
            ),
            preset(
                "spin-triangle",
                "Spinning triangle",
                vec![layer(
                    Generator::Polygon {
                        sides: 3,
                        radius: 0.6,
                    },
                    ColorSource::Solid {
                        rgb: [0.0, 1.0, 0.2],
                    },
                    45.0,
                    vec![],
                )],
            ),
            preset(
                "lissajous",
                "Lissajous 3:2",
                vec![layer(
                    Generator::Lissajous {
                        a: 3.0,
                        b: 2.0,
                        delta: 0.5,
                        size: 0.6,
                    },
                    ColorSource::Rainbow { speed: 0.1 },
                    10.0,
                    vec![],
                )],
            ),
            preset(
                "bass-spiral",
                "Bass spiral",
                vec![layer(
                    Generator::Spiral {
                        turns: 5.0,
                        size: 0.7,
                    },
                    ColorSource::Palette {
                        colors: vec![[1.0, 0.0, 0.6], [0.2, 0.2, 1.0]],
                        speed: 0.4,
                    },
                    -30.0,
                    vec![Modulation {
                        target: ModTarget::Scale,
                        source: ModSource::Audio {
                            feature: AudioFeature::Bass,
                        },
                        amount: 0.4,
                    }],
                )],
            ),
            preset(
                "double-hex",
                "Hex tunnel",
                vec![
                    layer(
                        Generator::Polygon {
                            sides: 6,
                            radius: 0.7,
                        },
                        ColorSource::Solid {
                            rgb: [0.0, 0.6, 1.0],
                        },
                        20.0,
                        vec![],
                    ),
                    layer(
                        Generator::Polygon {
                            sides: 6,
                            radius: 0.35,
                        },
                        ColorSource::Solid {
                            rgb: [1.0, 0.0, 0.8],
                        },
                        -40.0,
                        vec![],
                    ),
                ],
            ),
        ]
    }
}
