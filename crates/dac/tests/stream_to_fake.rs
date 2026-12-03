//! End-to-end: stream a circle into the fake Ether Dream over real TCP.

use std::net::{IpAddr, Ipv4Addr};
use std::time::{Duration, Instant};

use dac::LaserOutput;
use dac::etherdream::{EtherDreamOutput, StreamConfig};
use dac::sim::{self, FakeConfig};
use ether_dream::PlaybackState;
use laser_core::Point;

#[test]
fn streams_without_underflow() {
    let fake = sim::spawn(FakeConfig {
        bind: IpAddr::V4(Ipv4Addr::LOCALHOST),
        tcp_port: 0,
        broadcast: false,
        ..FakeConfig::default()
    })
    .unwrap();
    // Generous latency target so a loaded machine doesn't flake.
    let cfg = StreamConfig {
        target_buffer_points: 1500,
        ..StreamConfig::default()
    };
    let mut out = EtherDreamOutput::connect(fake.info(), cfg).unwrap();

    let circle: Vec<Point> = (0..300)
        .map(|i| {
            let a = i as f32 / 300.0 * std::f32::consts::TAU;
            Point::new(a.cos() * 0.5, a.sin() * 0.5, 0.0, 1.0, 0.0)
        })
        .collect();

    let mut cursor = 0;
    let start = Instant::now();
    while start.elapsed() < Duration::from_millis(400) {
        let n = out.writable();
        if n > 0 {
            let chunk: Vec<Point> = (0..n)
                .map(|i| circle[(cursor + i) % circle.len()])
                .collect();
            cursor = (cursor + n) % circle.len();
            out.write(&chunk).unwrap();
        }
        std::thread::sleep(Duration::from_millis(2));
    }

    assert_eq!(out.status().unwrap().playback_state, PlaybackState::Playing);
    let stats = fake.stats.lock().unwrap().clone();
    assert!(
        stats.points_played > 5_000,
        "played {}",
        stats.points_played
    );
    assert_eq!(stats.underflows, 0);
    assert!(stats.last_points.len() <= dac::sim::PREVIEW_WINDOW);
    out.stop().unwrap();
}
