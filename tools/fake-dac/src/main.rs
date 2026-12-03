//! `cargo run -p fake-dac -- [--port 7765] [--no-broadcast]`
//!
//! Pretends to be an Ether Dream so the firmware, simulator or any ILDA
//! software can stream to it. Prints throughput, underflows and a coarse
//! ASCII render of the latest points once per second.

use std::time::Duration;

use dac::sim::{self, FakeConfig};

fn main() -> std::io::Result<()> {
    let mut cfg = FakeConfig::default();
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--port" => {
                cfg.tcp_port = args
                    .next()
                    .and_then(|p| p.parse().ok())
                    .expect("--port <u16>");
            }
            "--no-broadcast" => cfg.broadcast = false,
            other => {
                eprintln!("unknown argument {other}\nusage: fake-dac [--port N] [--no-broadcast]");
                std::process::exit(2);
            }
        }
    }
    let dac = sim::spawn(cfg)?;
    println!("fake Ether Dream listening on {}", dac.local_addr);

    let mut last_played = 0;
    loop {
        std::thread::sleep(Duration::from_secs(1));
        let s = dac.stats.lock().expect("stats").clone();
        println!(
            "\nconn={} rx={} played={} ({} pps) underflows={}",
            s.connections,
            s.points_received,
            s.points_played,
            s.points_played - last_played,
            s.underflows
        );
        last_played = s.points_played;
        print!("{}", ascii_preview(&s.last_points, 48, 16));
    }
}

fn ascii_preview(points: &[ether_dream::DacPoint], w: usize, h: usize) -> String {
    let mut grid = vec![vec![' '; w]; h];
    for p in points.iter().filter(|p| p.r | p.g | p.b != 0) {
        let x = (f32::midpoint(f32::from(p.x) / 32768.0, 1.0) * (w - 1) as f32) as usize;
        let y = ((1.0 - f32::midpoint(f32::from(p.y) / 32768.0, 1.0)) * (h - 1) as f32) as usize;
        grid[y.min(h - 1)][x.min(w - 1)] = '#';
    }
    let mut out = String::new();
    for row in grid {
        out.push('|');
        out.extend(row);
        out.push_str("|\n");
    }
    out
}
