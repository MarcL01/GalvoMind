//! Platform-independent laser point pipeline.
//!
//! `no_std` + `alloc` so the *exact same code* runs on the ESP32-P4 (real
//! output), in the browser via WASM (editor previews) and on the desktop
//! (simulator, tests). If a preview looks right in the web editor, the laser
//! receives the same points.
//!
//! Pipeline (see `docs/architecture.md`):
//!
//! ```text
//! show engine ─► Frame (paths) ─► blanking::join ─► Transform ─► ColorCalibration ─► Safety ─► DAC
//! ```
#![no_std]
extern crate alloc;

pub mod blanking;
pub mod color;
pub mod frame;
pub mod point;
pub mod safety;
pub mod transform;

pub use frame::{Frame, Path};
pub use point::Point;
