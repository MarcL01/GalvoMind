//! A fake Ether Dream that speaks the real protocol over real sockets.
//!
//! Used by integration tests, `tools/fake-dac` and the desktop simulator so the
//! whole stack can be developed without hardware.

use std::io::{self, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use ether_dream::{
    Broadcast, DacPoint, DacStatus, LightEngineState, PlaybackState, Response, ResponseKind,
};

#[derive(Debug, Clone)]
pub struct FakeConfig {
    pub mac: [u8; 6],
    pub buffer_capacity: u16,
    pub max_point_rate: u32,
    /// TCP port (0 = pick a free one).
    pub tcp_port: u16,
    /// Broadcast presence on UDP 7654 like a real DAC.
    pub broadcast: bool,
}

impl Default for FakeConfig {
    fn default() -> Self {
        Self {
            mac: [0x02, 0xED, 0x00, 0x00, 0x00, 0x01],
            buffer_capacity: 1800,
            max_point_rate: 100_000,
            tcp_port: ether_dream::COMMAND_PORT,
            broadcast: true,
        }
    }
}

/// Counters exposed for tests and the CLI.
#[derive(Debug, Clone, Default)]
pub struct SimStats {
    pub connections: u64,
    pub points_received: u64,
    pub points_played: u64,
    pub underflows: u64,
    /// Most recent received points (for a text/ASCII preview).
    pub last_points: Vec<DacPoint>,
}

#[derive(Debug)]
pub struct FakeEtherDream {
    pub local_addr: SocketAddr,
    pub stats: Arc<Mutex<SimStats>>,
}

struct State {
    status: DacStatus,
    fullness: f64,
    last_tick: Instant,
}

impl State {
    fn tick(&mut self, stats: &Mutex<SimStats>) {
        let dt = self.last_tick.elapsed().as_secs_f64();
        self.last_tick = Instant::now();
        if self.status.playback_state != PlaybackState::Playing {
            return;
        }
        let consumed = f64::from(self.status.point_rate) * dt;
        let mut s = stats.lock().expect("stats lock");
        if consumed >= self.fullness {
            s.points_played += self.fullness as u64;
            s.underflows += 1;
            self.fullness = 0.0;
            self.status.playback_state = PlaybackState::Idle;
            self.status.playback_flags |= 0b10; // underflow flag (verify bit on hardware)
        } else {
            s.points_played += consumed as u64;
            self.fullness -= consumed;
        }
        self.status.buffer_fullness = self.fullness as u16;
    }
}

/// Start the fake DAC on background threads.
///
/// # Errors
/// Fails if the TCP listener cannot be bound.
pub fn spawn(cfg: FakeConfig) -> io::Result<FakeEtherDream> {
    let listener = TcpListener::bind(("0.0.0.0", cfg.tcp_port))?;
    let local_addr = listener.local_addr()?;
    let stats = Arc::new(Mutex::new(SimStats::default()));

    {
        let (cfg, stats) = (cfg.clone(), Arc::clone(&stats));
        thread::spawn(move || {
            for conn in listener.incoming().flatten() {
                stats.lock().expect("stats lock").connections += 1;
                let (cfg, stats) = (cfg.clone(), Arc::clone(&stats));
                thread::spawn(move || {
                    if let Err(e) = handle(conn, &cfg, &stats) {
                        log::info!("fake-dac: connection closed: {e}");
                    }
                });
            }
        });
    }

    if cfg.broadcast {
        thread::spawn(move || broadcast_loop(&cfg));
    }
    Ok(FakeEtherDream { local_addr, stats })
}

fn idle_status() -> DacStatus {
    DacStatus {
        protocol: 0,
        light_engine_state: LightEngineState::Ready,
        playback_state: PlaybackState::Idle,
        source: 0,
        light_engine_flags: 0,
        playback_flags: 0,
        source_flags: 0,
        buffer_fullness: 0,
        point_rate: 0,
        point_count: 0,
    }
}

fn broadcast_loop(cfg: &FakeConfig) {
    let Ok(sock) = UdpSocket::bind("0.0.0.0:0") else {
        return;
    };
    let _ = sock.set_broadcast(true);
    let b = Broadcast {
        mac_address: cfg.mac,
        hw_revision: 0,
        sw_revision: 0,
        buffer_capacity: cfg.buffer_capacity,
        max_point_rate: cfg.max_point_rate,
        status: idle_status(),
    };
    let mut buf = [0u8; Broadcast::SIZE];
    b.encode(&mut buf);
    loop {
        let _ = sock.send_to(&buf, ("255.255.255.255", ether_dream::BROADCAST_PORT));
        thread::sleep(Duration::from_secs(1));
    }
}

fn respond(
    s: &mut TcpStream,
    kind: ResponseKind,
    command: u8,
    status: DacStatus,
) -> io::Result<()> {
    let mut buf = [0u8; Response::SIZE];
    Response {
        kind,
        command,
        status,
    }
    .encode(&mut buf);
    s.write_all(&buf)
}

fn handle(mut s: TcpStream, cfg: &FakeConfig, stats: &Mutex<SimStats>) -> io::Result<()> {
    s.set_nodelay(true)?;
    let mut st = State {
        status: idle_status(),
        fullness: 0.0,
        last_tick: Instant::now(),
    };
    respond(&mut s, ResponseKind::Ack, b'?', st.status)?;
    let mut op = [0u8; 1];
    loop {
        s.read_exact(&mut op)?;
        st.tick(stats);
        let ps = st.status.playback_state;
        let kind = match op[0] {
            b'?' => ResponseKind::Ack,
            b'p' if st.status.light_engine_state == LightEngineState::EmergencyStop => {
                ResponseKind::NakStop
            }
            b'p' if ps == PlaybackState::Idle => {
                st.status.playback_state = PlaybackState::Prepared;
                st.status.playback_flags = 0;
                ResponseKind::Ack
            }
            b'b' => {
                let mut a = [0u8; 6];
                s.read_exact(&mut a)?;
                if ps == PlaybackState::Prepared && st.fullness > 0.0 {
                    st.status.point_rate =
                        u32::from_le_bytes([a[2], a[3], a[4], a[5]]).min(cfg.max_point_rate);
                    st.status.playback_state = PlaybackState::Playing;
                    ResponseKind::Ack
                } else {
                    ResponseKind::NakInvalid
                }
            }
            b'q' => {
                let mut a = [0u8; 4];
                s.read_exact(&mut a)?;
                ResponseKind::Ack
            }
            b'd' => {
                let mut n = [0u8; 2];
                s.read_exact(&mut n)?;
                let n = usize::from(u16::from_le_bytes(n));
                let mut data = vec![0u8; n * DacPoint::SIZE];
                s.read_exact(&mut data)?;
                if ps == PlaybackState::Idle {
                    ResponseKind::NakInvalid
                } else if st.fullness as usize + n > usize::from(cfg.buffer_capacity) {
                    ResponseKind::NakFull
                } else {
                    st.fullness += n as f64;
                    st.status.buffer_fullness = st.fullness as u16;
                    let mut g = stats.lock().expect("stats lock");
                    g.points_received += n as u64;
                    g.last_points = data
                        .as_chunks::<{ DacPoint::SIZE }>()
                        .0
                        .iter()
                        .map(|c| DacPoint::decode(c))
                        .collect();
                    ResponseKind::Ack
                }
            }
            b's' => {
                st.status.playback_state = PlaybackState::Idle;
                st.fullness = 0.0;
                st.status.buffer_fullness = 0;
                ResponseKind::Ack
            }
            0x00 | 0xFF => {
                st.status.light_engine_state = LightEngineState::EmergencyStop;
                st.status.playback_state = PlaybackState::Idle;
                st.fullness = 0.0;
                ResponseKind::Ack
            }
            b'c' => {
                st.status.light_engine_state = LightEngineState::Ready;
                ResponseKind::Ack
            }
            _ => ResponseKind::NakInvalid,
        };
        respond(&mut s, kind, op[0], st.status)?;
    }
}
