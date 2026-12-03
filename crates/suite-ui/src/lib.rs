//! The design & control suite, shared by the browser build (`web/`) and the
//! desktop emulator.
//!
//! [`Suite::new`] creates the window and starts the live preview. Device
//! connectivity (status, presets, commands, auth, display mirror) goes
//! through the device API; see docs/web-suite.md. TODO(phase-3): `DeviceApi`
//! client (HTTP + WebSocket) for WASM and a direct in-process client for the
//! emulator.

#[allow(clippy::all, clippy::pedantic, missing_debug_implementations)]
mod generated {
    slint::include_modules!();
}

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

pub use generated::{PresetItem, SuiteWindow};
use laser_core::blanking::{self, BlankingConfig};
use show_model::Preset;
use slint::{ComponentHandle, Image, Rgba8Pixel, SharedPixelBuffer, VecModel};
use web_time::Instant;

/// Size of the editor preview image in pixels.
const PREVIEW_PX: u32 = 520;

/// Owns the window and the timer that animates the preview.
#[allow(missing_debug_implementations)]
pub struct Suite {
    pub window: SuiteWindow,
    _timer: slint::Timer,
}

impl Suite {
    /// Create the suite with a local preset library (demo presets until the
    /// device API is wired up).
    ///
    /// # Errors
    /// If the window cannot be created.
    pub fn new(presets: Vec<Preset>) -> Result<Self, slint::PlatformError> {
        let window = SuiteWindow::new()?;
        let items: Vec<PresetItem> = presets
            .iter()
            .map(|p| PresetItem {
                id: p.id.as_str().into(),
                name: p.name.as_str().into(),
            })
            .collect();
        window.set_presets(Rc::new(VecModel::from(items)).into());
        window.set_connection_label("Offline: local preview".into());
        window.on_unlock(|_pw| {
            // TODO(phase-1): challenge/response against the device (api-types::auth).
        });

        let presets = Rc::new(RefCell::new(presets));
        let start = Instant::now();
        let timer = slint::Timer::default();
        let weak = window.as_weak();
        timer.start(
            slint::TimerMode::Repeated,
            Duration::from_millis(33),
            move || {
                let Some(w) = weak.upgrade() else { return };
                if w.get_page() != 1 {
                    return; // only render while the editor is visible
                }
                let presets = presets.borrow();
                let Some(preset) = usize::try_from(w.get_selected_preset())
                    .ok()
                    .and_then(|i| presets.get(i))
                else {
                    return;
                };
                let (image, stats) = render_preview(preset, start.elapsed().as_secs_f32());
                w.set_preview(image);
                w.set_preview_stats(stats.into());
            },
        );
        Ok(Self {
            window,
            _timer: timer,
        })
    }
}

/// Render one preview frame with exactly the pipeline the device uses.
#[must_use]
pub fn render_preview(preset: &Preset, t: f32) -> (Image, String) {
    let frame = show_engine::render(preset, t, &audio_ai::ShowControl::default());
    let points = blanking::join(&frame, &BlankingConfig::default());
    let lit = points.iter().filter(|p| !p.is_blank()).count();
    let rgba = laser_preview::render_rgba(
        &points,
        PREVIEW_PX,
        PREVIEW_PX,
        &laser_preview::Style::default(),
    );
    let buf = SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(&rgba, PREVIEW_PX, PREVIEW_PX);
    let ms_at_30k = points.len() as f32 / 30.0;
    (
        Image::from_rgba8(buf),
        format!(
            "{} points ({lit} lit) - {ms_at_30k:.1} ms per frame at 30 kpps",
            points.len()
        ),
    )
}
