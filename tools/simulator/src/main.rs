//! Desktop stand-in for the device.
//!
//! ```text
//! cargo run -p simulator              # in-process fake Ether Dream
//! cargo run -p simulator -- --discover  # use real Ether Dreams found on the LAN
//! ```
//!
//! Runs the real touchscreen UI (same .slint, same software renderer) and the
//! real `engine` crate, exactly like the firmware, just with desktop threads
//! instead of core-pinned FreeRTOS tasks.

use std::net::{IpAddr, Ipv4Addr};
use std::sync::Arc;
use std::time::Duration;

use dac::{DacId, DacInfo, DacKind};
use engine::{Command, EngineConfig, StdSpawner};
use show_model::{ColorSource, Generator, Layer, Preset, TransformParams};
use slint::ComponentHandle;
use ui_device::{DeviceUi, UiAction, UiModel};

fn demo_presets() -> Vec<Preset> {
    let layer = |generator, color, spin| Layer {
        generator,
        color,
        transform: TransformParams {
            spin,
            ..TransformParams::default()
        },
        modulations: vec![],
    };
    let preset = |id: &str, name: &str, l| Preset {
        id: id.into(),
        name: name.into(),
        layers: vec![l],
    };
    vec![
        preset(
            "circle",
            "Rainbow circle",
            layer(
                Generator::Circle { radius: 0.6 },
                ColorSource::Rainbow { speed: 0.3 },
                0.0,
            ),
        ),
        preset(
            "tri",
            "Spinning triangle",
            layer(
                Generator::Polygon {
                    sides: 3,
                    radius: 0.6,
                },
                ColorSource::Solid {
                    rgb: [0.0, 1.0, 0.2],
                },
                45.0,
            ),
        ),
        preset(
            "liss",
            "Lissajous 3:2",
            layer(
                Generator::Lissajous {
                    a: 3.0,
                    b: 2.0,
                    delta: 0.5,
                    size: 0.6,
                },
                ColorSource::Rainbow { speed: 0.1 },
                10.0,
            ),
        ),
    ]
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let discover = std::env::args().any(|a| a == "--discover");
    let mut cfg = EngineConfig {
        presets: demo_presets(),
        ..EngineConfig::default()
    };
    let fake = if discover {
        None
    } else {
        let fake = dac::sim::spawn(dac::sim::FakeConfig {
            tcp_port: 0,
            broadcast: false,
            ..Default::default()
        })?;
        println!(
            "streaming to in-process fake Ether Dream on {}",
            fake.local_addr
        );
        cfg.discovery_port = None;
        cfg.stream.port = fake.local_addr.port();
        cfg.static_dacs = vec![DacInfo {
            id: DacId([0x02, 0xED, 0, 0, 0, 1]),
            kind: DacKind::EtherDream {
                hw_revision: 0,
                sw_revision: 0,
            },
            addr: IpAddr::V4(Ipv4Addr::LOCALHOST),
            buffer_capacity: 1800,
            max_point_rate: 100_000,
        }];
        Some(fake)
    };
    let engine = engine::start(cfg, &(Arc::new(StdSpawner) as Arc<dyn engine::Spawner>))?;
    engine.send(Command::SelectPreset(0));

    let ui = DeviceUi::new()?;
    {
        let engine = engine.clone();
        ui_device::connect_actions(&ui, move |a| {
            engine.send(match a {
                UiAction::TogglePlay => Command::TogglePlay,
                UiAction::Blackout => Command::Blackout,
                UiAction::NextPreset => Command::NextPreset,
                UiAction::PrevPreset => Command::PrevPreset,
                UiAction::SetBrightness(v) => Command::SetBrightness(v),
            });
        });
    }

    let timer = slint::Timer::default();
    let weak = ui.as_weak();
    timer.start(
        slint::TimerMode::Repeated,
        Duration::from_millis(100),
        move || {
            let Some(ui) = weak.upgrade() else { return };
            let s = engine.status();
            let underflows = fake
                .as_ref()
                .map_or(0, |f| f.stats.lock().expect("stats").underflows);
            ui_device::apply(
                &ui,
                &UiModel {
                    playing: s.playing,
                    preset_name: s.preset_name,
                    dac_online: s.dacs.iter().filter(|d| d.connected).count() as u32,
                    dac_total: s.dacs.len() as u32,
                    wifi_ok: true,
                    ip_address: format!("simulator (uf {underflows})"),
                    audio_level: 0.0,
                    brightness: s.brightness,
                },
            );
        },
    );
    ui.run()?;
    Ok(())
}
