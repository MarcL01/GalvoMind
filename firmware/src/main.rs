//! ESP32-P4 firmware entry point.
//!
//! Core allocation (see docs/architecture.md#core-allocation):
//!
//! | Core | Tasks                                                         |
//! |------|---------------------------------------------------------------|
//! | 0    | Wi-Fi (esp_hosted <-> C6), HTTP/WebSocket server, Slint UI    |
//! | 1    | lwIP tcpip, laser render, one streamer per DAC, audio + model |
//!
//! STATUS: skeleton. Not yet compiled against ESP-IDF; phase 0 is getting
//! this to build and blink a frame on the LCD.

mod audio;
mod config;
mod display;
mod net;
mod tasks;
mod web;

use std::sync::Arc;

use esp_idf_svc::eventloop::EspSystemEventLoop;
use esp_idf_svc::hal::peripherals::Peripherals;
use esp_idf_svc::nvs::EspDefaultNvsPartition;

fn main() -> anyhow::Result<()> {
    esp_idf_svc::sys::link_patches();
    esp_idf_svc::log::EspLogger::initialize_default();
    log::info!("laser controller {} starting", env!("CARGO_PKG_VERSION"));

    let cfg = config::CONFIG;
    let peripherals = Peripherals::take()?;
    let sysloop = EspSystemEventLoop::take()?;
    let nvs = EspDefaultNvsPartition::take()?;

    // Networking first: the engine's discovery socket binds on the laser LAN.
    let _net = net::start(&cfg, sysloop, nvs)?;

    // Core 1: the laser engine (render + per-DAC streamers + discovery).
    let spawner: Arc<dyn engine::Spawner> = Arc::new(tasks::PinnedSpawner);
    let engine = engine::start(engine::EngineConfig::default(), &spawner)?;

    // Core 1 (low priority): audio capture + analysis feeding the engine.
    audio::start(&engine)?;

    // Core 0: web server (REST + WebSocket + static web suite).
    let mirror = display::MirrorHub::default();
    let (touch_tx, touch_rx) = std::sync::mpsc::channel();
    let _http = web::start(&cfg, engine.clone(), mirror.clone(), touch_tx)?;

    // Core 0: the UI runs on the main task forever.
    display::run(peripherals, engine, &mirror, &touch_rx)
}
