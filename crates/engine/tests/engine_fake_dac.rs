//! Full engine (render + streamer) against the fake Ether Dream.

use std::net::{IpAddr, Ipv4Addr};
use std::sync::Arc;
use std::time::Duration;

use dac::{DacId, DacInfo, DacKind};
use engine::{Command, EngineConfig, StdSpawner};
use show_model::{ColorSource, Generator, Layer, Preset, TransformParams};

#[test]
fn plays_preset_to_fake_dac() {
    let fake = dac::sim::spawn(dac::sim::FakeConfig {
        tcp_port: 0,
        broadcast: false,
        ..Default::default()
    })
    .unwrap();
    let cfg = EngineConfig {
        presets: vec![Preset {
            id: "c".into(),
            name: "Circle".into(),
            layers: vec![Layer {
                generator: Generator::Circle { radius: 0.5 },
                color: ColorSource::Solid {
                    rgb: [0.0, 1.0, 0.0],
                },
                transform: TransformParams::default(),
                modulations: vec![],
            }],
        }],
        stream: dac::etherdream::StreamConfig {
            port: fake.local_addr.port(),
            target_buffer_points: 1500,
            ..Default::default()
        },
        discovery_port: None,
        static_dacs: vec![DacInfo {
            id: DacId([1; 6]),
            kind: DacKind::EtherDream {
                hw_revision: 0,
                sw_revision: 0,
            },
            addr: IpAddr::V4(Ipv4Addr::LOCALHOST),
            buffer_capacity: 1800,
            max_point_rate: 100_000,
        }],
        ..EngineConfig::default()
    };
    let engine = engine::start(cfg, &(Arc::new(StdSpawner) as Arc<dyn engine::Spawner>)).unwrap();
    engine.send(Command::Play);
    std::thread::sleep(Duration::from_millis(500));

    let st = engine.status();
    assert!(st.playing);
    assert_eq!(st.preset_name, "Circle");
    assert_eq!(st.dacs.len(), 1);
    assert!(st.dacs[0].connected);
    let stats = fake.stats.lock().unwrap().clone();
    assert_eq!(stats.underflows, 0);
    // Lit green points reached the DAC.
    assert!(stats.last_points.iter().any(|p| p.g > 0 && p.r == 0));
}
