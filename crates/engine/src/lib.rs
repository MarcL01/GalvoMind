//! The laser engine.
//!
//! ```text
//!  commands (UI / web / AI) ──► render task ──► FrameMailbox ──► streamer task per DAC ──► network
//!                                   ▲                                 (one per Ether Dream)
//!  discovery task ── new DACs ──────┘
//! ```
//!
//! * The **render task** owns all show state, renders at a fixed rate and
//!   publishes complete, safety-checked point loops.
//! * Each **streamer task** keeps its DAC's buffer at the latency target and
//!   only ever swaps frames at loop boundaries (no tearing). It never blocks
//!   on the renderer; if no new frame is ready it repeats the current one.
//! * Tasks are created through [`Spawner`], so the firmware can pin them to
//!   the real-time core with chosen priorities while the emulator uses plain
//!   threads.

mod mailbox;
mod render;
mod stream;

use std::io;
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use audio_ai::ShowControl;
use dac::DacInfo;
use dac::etherdream::StreamConfig;
use laser_core::blanking::BlankingConfig;
use laser_core::safety::SafetyConfig;
use show_model::Preset;

pub use mailbox::FrameMailbox;

/// What kind of task is being spawned; the platform maps this to core/priority.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskRole {
    Render,
    Stream,
    Discovery,
}

/// Platform hook for creating tasks.
pub trait Spawner: Send + Sync + 'static {
    /// # Errors
    /// If the task cannot be created.
    fn spawn(&self, name: &str, role: TaskRole, f: Box<dyn FnOnce() + Send>) -> io::Result<()>;
}

/// Plain `std::thread` spawner (desktop, tests).
#[derive(Debug, Default, Clone, Copy)]
pub struct StdSpawner;

impl Spawner for StdSpawner {
    fn spawn(&self, name: &str, _role: TaskRole, f: Box<dyn FnOnce() + Send>) -> io::Result<()> {
        std::thread::Builder::new()
            .name(name.into())
            .spawn(f)
            .map(|_| ())
    }
}

#[derive(Debug, Clone)]
pub struct EngineConfig {
    pub presets: Vec<Preset>,
    pub stream: StreamConfig,
    /// Listen for Ether Dream broadcasts on this UDP port (`None` disables discovery).
    pub discovery_port: Option<u16>,
    /// DACs to use without discovery (e.g. a known IP, or the fake DAC).
    pub static_dacs: Vec<DacInfo>,
    pub fps: u32,
    pub safety: SafetyConfig,
    pub blanking: BlankingConfig,
}

impl Default for EngineConfig {
    fn default() -> Self {
        Self {
            presets: Vec::new(),
            stream: StreamConfig::default(),
            // Ether Dream broadcast port.
            // Ether Dream broadcast port. Only the firmware listens for real
            // DACs; elsewhere DACs are added explicitly (ADR 0005).
            discovery_port: if cfg!(target_os = "espidf") {
                Some(7654)
            } else {
                None
            },
            static_dacs: Vec::new(),
            fps: 60,
            safety: SafetyConfig::default(),
            blanking: BlankingConfig::default(),
        }
    }
}

/// Commands accepted by the engine (from the touchscreen, web API or AI).
#[derive(Debug, Clone)]
pub enum Command {
    Play,
    Stop,
    TogglePlay,
    Blackout,
    NextPreset,
    PrevPreset,
    SelectPreset(usize),
    SetBrightness(f32),
    SetPresets(Vec<Preset>),
    Audio(ShowControl),
}

/// Live state of one DAC.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DacState {
    pub info: DacInfo,
    pub connected: bool,
    pub buffer_fullness: u16,
    pub reconnects: u32,
}

/// Snapshot of engine state for the UI and web API.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct EngineStatus {
    pub playing: bool,
    pub preset_index: usize,
    pub preset_name: String,
    pub brightness: f32,
    pub dacs: Vec<DacState>,
    pub frames_rendered: u64,
}

/// Cheap, cloneable handle used by every other part of the system.
#[derive(Debug, Clone)]
pub struct EngineHandle {
    cmd: Sender<Command>,
    dacs: Sender<DacInfo>,
    status: Arc<Mutex<EngineStatus>>,
}

impl EngineHandle {
    /// Send a command; silently ignored if the engine has stopped.
    pub fn send(&self, c: Command) {
        let _ = self.cmd.send(c);
    }

    /// Start streaming to a DAC (no-op if it is already known).
    pub fn add_dac(&self, info: DacInfo) {
        let _ = self.dacs.send(info);
    }

    #[must_use]
    pub fn status(&self) -> EngineStatus {
        self.status.lock().expect("status lock").clone()
    }
}

/// Start the engine's tasks.
///
/// # Errors
/// If a task cannot be spawned or the discovery socket cannot be bound.
pub fn start(cfg: EngineConfig, spawner: &Arc<dyn Spawner>) -> io::Result<EngineHandle> {
    let (cmd_tx, cmd_rx) = mpsc::channel();
    let (dac_tx, dac_rx) = mpsc::channel::<DacInfo>();
    let status = Arc::new(Mutex::new(EngineStatus {
        brightness: 0.8,
        ..EngineStatus::default()
    }));

    for d in &cfg.static_dacs {
        let _ = dac_tx.send(d.clone());
    }

    if let Some(port) = cfg.discovery_port {
        let dac_tx = dac_tx.clone();
        let mut disc = dac::discovery::Discovery::bind_port(port)?;
        spawner.spawn(
            "discovery",
            TaskRole::Discovery,
            Box::new(move || {
                loop {
                    if disc.poll(Duration::from_millis(500)).is_ok() {
                        for d in disc.dacs() {
                            if dac_tx.send(d).is_err() {
                                return;
                            }
                        }
                    }
                }
            }),
        )?;
    }

    let render = render::Renderer::new(cfg, Arc::clone(&status), Arc::clone(spawner));
    spawner.spawn(
        "render",
        TaskRole::Render,
        Box::new(move || render.run(&cmd_rx, &dac_rx)),
    )?;
    Ok(EngineHandle {
        cmd: cmd_tx,
        dacs: dac_tx,
        status,
    })
}
