//! Desktop device emulator: `cargo xtask emulator` (or `cargo run -p emulator`).
//!
//! Runs the same code as the ESP32, minus the hardware:
//!
//! * **Device window**: the real 2" Slint UI (`ui-device`), software renderer.
//! * **Rig window**: simulated Ether Dreams with a live preview of what each
//!   projector would draw; add DACs, unplug/replug them to test reconnects.
//! * **Design suite**: the same `suite-ui` the browser loads, run natively;
//!   its Display page mirrors the device window.
//! * The real `engine` crate drives everything, exactly as on core 1.
//!
//! Real DACs are off limits here by design (ADR 0005): every simulated DAC
//! listens on loopback only.
//!
//! TODO(phase-1): serve the device HTTP/WebSocket API locally so the browser
//! build of the suite can be developed against the emulator.

// No console window for release builds on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::cell::RefCell;
use std::net::{IpAddr, Ipv4Addr};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use dac::sim::{FakeConfig, FakeEtherDream};
use engine::{Command, EngineConfig, EngineHandle, StdSpawner};
use laser_core::Point;
use slint::{ComponentHandle, Image, ModelRc, Rgba8Pixel, SharedPixelBuffer, VecModel};
use ui_device::{DeviceUi, UiAction, UiModel};

#[allow(clippy::all, clippy::pedantic, missing_debug_implementations)]
mod generated {
    slint::include_modules!();
}
use generated::{DacView, RigWindow};

const MAX_DACS: usize = 4;
const PREVIEW_PX: u32 = 240;

struct Rig {
    engine: EngineHandle,
    dacs: Vec<FakeEtherDream>,
}

impl Rig {
    fn add_dac(&mut self) -> std::io::Result<()> {
        let n = self.dacs.len() as u8 + 1;
        let fake = dac::sim::spawn(FakeConfig {
            mac: [0x02, 0xED, 0x00, 0x00, 0x00, n],
            bind: IpAddr::V4(Ipv4Addr::LOCALHOST),
            tcp_port: 0,
            broadcast: false,
            ..FakeConfig::default()
        })?;
        self.engine.add_dac(fake.info());
        self.dacs.push(fake);
        Ok(())
    }
}

fn to_point(p: &ether_dream::DacPoint) -> Point {
    let c = |v: u16| f32::from(v) / f32::from(u16::MAX);
    Point::new(
        f32::from(p.x) / f32::from(i16::MAX),
        f32::from(p.y) / f32::from(i16::MAX),
        c(p.r),
        c(p.g),
        c(p.b),
    )
}

fn preview_image(points: &[Point]) -> Image {
    let rgba = laser_preview::render_rgba(
        points,
        PREVIEW_PX,
        PREVIEW_PX,
        &laser_preview::Style::default(),
    );
    Image::from_rgba8(SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(
        &rgba, PREVIEW_PX, PREVIEW_PX,
    ))
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let engine = engine::start(
        EngineConfig {
            presets: show_engine::demo::presets(),
            ..EngineConfig::default()
        },
        &(Arc::new(StdSpawner) as Arc<dyn engine::Spawner>),
    )?;
    engine.send(Command::SelectPreset(0));
    let rig = Rc::new(RefCell::new(Rig {
        engine: engine.clone(),
        dacs: Vec::new(),
    }));
    rig.borrow_mut().add_dac()?;

    // Device window (the 2" screen).
    let device = DeviceUi::new()?;
    {
        let engine = engine.clone();
        ui_device::connect_actions(&device, move |a| {
            engine.send(match a {
                UiAction::TogglePlay => Command::TogglePlay,
                UiAction::Blackout => Command::Blackout,
                UiAction::NextPreset => Command::NextPreset,
                UiAction::PrevPreset => Command::PrevPreset,
                UiAction::SetBrightness(v) => Command::SetBrightness(v),
            });
        });
    }

    // Rig window.
    let rig_window = RigWindow::new()?;
    {
        let rig = Rc::clone(&rig);
        rig_window.on_add_dac(move || {
            let mut r = rig.borrow_mut();
            if r.dacs.len() < MAX_DACS
                && let Err(e) = r.add_dac()
            {
                eprintln!("could not start simulated DAC: {e}");
            }
        });
    }
    {
        let rig = Rc::clone(&rig);
        rig_window.on_toggle_dac(move |i| {
            let r = rig.borrow();
            if let Some(d) = usize::try_from(i).ok().and_then(|i| r.dacs.get(i)) {
                d.set_online(!d.is_online());
            }
        });
    }

    // Design suite, opened on demand.
    let suite: Rc<RefCell<Option<suite_ui::Suite>>> = Rc::new(RefCell::new(None));
    {
        let suite = Rc::clone(&suite);
        rig_window.on_open_suite(move || {
            let mut s = suite.borrow_mut();
            if s.is_none() {
                match suite_ui::Suite::new(show_engine::demo::presets()) {
                    Ok(new) => {
                        new.window
                            .set_connection_label("Emulator (in-process)".into());
                        *s = Some(new);
                    }
                    Err(e) => return eprintln!("could not open suite: {e}"),
                }
            }
            if let Some(s) = s.as_ref() {
                let _ = s.window.show();
            }
        });
    }

    // Refresh loop: engine -> device UI, fake DACs -> rig previews,
    // device window -> suite mirror.
    let timer = slint::Timer::default();
    {
        let (device_weak, rig_weak) = (device.as_weak(), rig_window.as_weak());
        let (rig, suite) = (Rc::clone(&rig), Rc::clone(&suite));
        let mut tick = 0u32;
        timer.start(
            slint::TimerMode::Repeated,
            Duration::from_millis(66),
            move || {
                tick = tick.wrapping_add(1);
                let (Some(device), Some(rig_window)) = (device_weak.upgrade(), rig_weak.upgrade())
                else {
                    return;
                };
                refresh(&engine, &device, &rig_window, &rig.borrow());

                // Mirror the device screen into the suite's Display page (~5 fps).
                if tick.is_multiple_of(3)
                    && let Some(s) = suite.borrow().as_ref()
                    && s.window.window().is_visible()
                    && let Ok(shot) = device.window().take_snapshot()
                {
                    s.window.set_device_screen(Image::from_rgba8(shot));
                }
            },
        );
    }

    device.show()?;
    rig_window.show()?;
    slint::run_event_loop()?;
    Ok(())
}

fn refresh(engine: &EngineHandle, device: &DeviceUi, rig_window: &RigWindow, rig: &Rig) {
    let status = engine.status();
    let online = status.dacs.iter().filter(|d| d.connected).count();
    ui_device::apply(
        device,
        &UiModel {
            playing: status.playing,
            preset_name: status.preset_name.clone(),
            dac_online: online as u32,
            dac_total: status.dacs.len() as u32,
            wifi_ok: true,
            ip_address: "emulator".into(),
            audio_level: 0.0,
            brightness: status.brightness,
        },
    );

    let views: Vec<DacView> = rig
        .dacs
        .iter()
        .enumerate()
        .map(|(i, d)| {
            let s = d.stats.lock().expect("stats").clone();
            let info = d.info();
            let streaming = s.connected
                && status
                    .dacs
                    .iter()
                    .any(|x| x.info.id == info.id && x.connected);
            let points: Vec<Point> = s.last_points.iter().map(to_point).collect();
            DacView {
                name: format!("Ether Dream #{}", i + 1).into(),
                address: format!("{}:{}  ({})", info.addr, info.port, info.id).into(),
                online: d.is_online(),
                streaming,
                stats: format!(
                    "{} pts played, {} underflows, {} connections",
                    s.points_played, s.underflows, s.connections
                )
                .into(),
                preview: preview_image(&points),
            }
        })
        .collect();
    rig_window.set_can_add(rig.dacs.len() < MAX_DACS);
    rig_window.set_dacs(ModelRc::new(VecModel::from(views)));
    rig_window.set_engine_stats(
        format!(
            "{} - preset \"{}\" - {} frames rendered",
            if status.playing { "PLAYING" } else { "stopped" },
            status.preset_name,
            status.frames_rendered
        )
        .into(),
    );
}
