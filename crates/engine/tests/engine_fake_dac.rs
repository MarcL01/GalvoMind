//! Full engine (render + streamer) against fake Ether Dreams.

use std::net::{IpAddr, Ipv4Addr};
use std::sync::Arc;
use std::time::Duration;

use engine::{Command, EngineConfig, EngineHandle, StdSpawner};

fn fake() -> dac::sim::FakeEtherDream {
    dac::sim::spawn(dac::sim::FakeConfig {
        bind: IpAddr::V4(Ipv4Addr::LOCALHOST),
        tcp_port: 0,
        broadcast: false,
        ..Default::default()
    })
    .unwrap()
}

fn start(cfg: EngineConfig) -> EngineHandle {
    engine::start(cfg, &(Arc::new(StdSpawner) as Arc<dyn engine::Spawner>)).unwrap()
}

fn wait_until(engine: &EngineHandle, f: impl Fn(&engine::EngineStatus) -> bool) -> bool {
    for _ in 0..50 {
        if f(&engine.status()) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    false
}

#[test]
fn plays_preset_to_fake_dac() {
    let fake = fake();
    let mut presets = show_engine::demo::presets();
    presets.truncate(1);
    presets[0].layers[0].color = show_model::ColorSource::Solid {
        rgb: [0.0, 1.0, 0.0],
    };
    let cfg = EngineConfig {
        presets,
        stream: dac::etherdream::StreamConfig {
            target_buffer_points: 1500,
            ..Default::default()
        },
        static_dacs: vec![fake.info()],
        ..EngineConfig::default()
    };
    let engine = start(cfg);
    engine.send(Command::Play);
    std::thread::sleep(Duration::from_millis(500));

    let st = engine.status();
    assert!(st.playing);
    assert_eq!(st.preset_name, "Rainbow circle");
    assert_eq!(st.dacs.len(), 1);
    assert!(st.dacs[0].connected);
    let stats = fake.stats.lock().unwrap().clone();
    assert_eq!(stats.underflows, 0);
    // Lit green points reached the DAC.
    assert!(stats.last_points.iter().any(|p| p.g > 0 && p.r == 0));
}

#[test]
fn reconnects_after_dac_is_unplugged() {
    let fake = fake();
    let cfg = EngineConfig {
        stream: dac::etherdream::StreamConfig {
            target_buffer_points: 1500,
            ..Default::default()
        },
        ..EngineConfig::default()
    };
    assert_eq!(
        cfg.discovery_port, None,
        "no discovery outside the firmware"
    );
    let engine = start(cfg);
    engine.add_dac(fake.info());

    let connected = |want: bool| {
        wait_until(&engine, |s| {
            s.dacs.first().is_some_and(|d| d.connected == want)
        })
    };
    assert!(connected(true), "connects");
    fake.set_online(false);
    assert!(connected(false), "notices unplug");
    fake.set_online(true);
    assert!(connected(true), "reconnects");
    assert!(engine.status().dacs[0].reconnects >= 1);
}

#[test]
fn drives_several_dacs() {
    let fakes: Vec<_> = (0..3).map(|_| fake()).collect();
    let engine = start(EngineConfig {
        presets: show_engine::demo::presets(),
        ..EngineConfig::default()
    });
    for (i, f) in fakes.iter().enumerate() {
        let mut info = f.info();
        info.id = dac::DacId([2, 0xED, 0, 0, 0, i as u8]);
        engine.add_dac(info);
    }
    engine.send(Command::Play);
    assert!(wait_until(&engine, |s| s.dacs.len() == 3
        && s.dacs.iter().all(|d| d.connected)));
    std::thread::sleep(Duration::from_millis(300));
    for f in &fakes {
        assert!(f.stats.lock().unwrap().points_received > 0);
    }
}
