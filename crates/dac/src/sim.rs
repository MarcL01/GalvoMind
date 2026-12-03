//! A fake Ether Dream that speaks the real protocol over real sockets.
//!
//! Used by integration tests, `tools/fake-dac` and the desktop emulator so the
//! whole stack can be developed without hardware.

use std::io::{self, Read, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use crate::{DacId, DacInfo, DacKind};
use ether_dream::{
    Broadcast, DacPoint, DacStatus, LightEngineState, PlaybackState, Response, ResponseKind,
};

#[derive(Debug, Clone)]
pub struct FakeConfig {
    pub mac: [u8; 6],
    /// Address to listen on. `0.0.0.0` (default) makes it reachable from an
    /// ESP32 on the LAN; the emulator and tests use loopback.
    pub bind: IpAddr,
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
            bind: IpAddr::V4(Ipv4Addr::UNSPECIFIED),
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
    /// A client is currently connected.
    pub connected: bool,
    /// The most recently received points, oldest first, at most
    /// [`PREVIEW_WINDOW`] (for laser previews).
    pub last_points: Vec<DacPoint>,
}

/// How many recent points [`SimStats::last_points`] keeps.
pub const PREVIEW_WINDOW: usize = 2048;

#[derive(Debug)]
pub struct FakeEtherDream {
    pub local_addr: SocketAddr,
    cfg: FakeConfig,
    pub stats: Arc<Mutex<SimStats>>,
    online: Arc<AtomicBool>,
}

impl FakeEtherDream {
    /// How to reach this DAC from the same machine.
    #[must_use]
    pub fn info(&self) -> DacInfo {
        let addr = match self.local_addr.ip() {
            ip if ip.is_unspecified() => IpAddr::V4(Ipv4Addr::LOCALHOST),
            ip => ip,
        };
        DacInfo {
            id: DacId(self.cfg.mac),
            kind: DacKind::EtherDream {
                hw_revision: 0,
                sw_revision: 0,
            },
            addr,
            port: self.local_addr.port(),
            buffer_capacity: self.cfg.buffer_capacity,
            max_point_rate: self.cfg.max_point_rate,
        }
    }

    /// Simulate plugging the DAC in or pulling its cable. While offline it
    /// drops the current connection and refuses new ones.
    pub fn set_online(&self, online: bool) {
        self.online.store(online, Ordering::Relaxed);
    }

    #[must_use]
    pub fn is_online(&self) -> bool {
        self.online.load(Ordering::Relaxed)
    }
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
    let listener = TcpListener::bind((cfg.bind, cfg.tcp_port))?;
    let local_addr = listener.local_addr()?;
    let stats = Arc::new(Mutex::new(SimStats::default()));
    let online = Arc::new(AtomicBool::new(true));

    {
        let (cfg, stats, online) = (cfg.clone(), Arc::clone(&stats), Arc::clone(&online));
        thread::spawn(move || {
            for conn in listener.incoming().flatten() {
                if !online.load(Ordering::Relaxed) {
                    continue; // "unplugged": accept and drop
                }
                stats.lock().expect("stats lock").connections += 1;
                let (cfg, stats, online) = (cfg.clone(), Arc::clone(&stats), Arc::clone(&online));
                thread::spawn(move || {
                    stats.lock().expect("stats lock").connected = true;
                    if let Err(e) = handle(conn, &cfg, &stats, &online) {
                        log::info!("fake-dac: connection closed: {e}");
                    }
                    stats.lock().expect("stats lock").connected = false;
                });
            }
        });
    }

    if cfg.broadcast {
        let cfg = cfg.clone();
        thread::spawn(move || broadcast_loop(&cfg));
    }
    Ok(FakeEtherDream {
        local_addr,
        cfg,
        stats,
        online,
    })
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

fn handle(
    mut s: TcpStream,
    cfg: &FakeConfig,
    stats: &Mutex<SimStats>,
    online: &AtomicBool,
) -> io::Result<()> {
    s.set_nodelay(true)?;
    let mut st = State {
        status: idle_status(),
        fullness: 0.0,
        last_tick: Instant::now(),
    };
    respond(&mut s, ResponseKind::Ack, b'?', st.status)?;
    // Short timeout so an "unplug" is noticed even while the client is idle.
    s.set_read_timeout(Some(Duration::from_millis(100)))?;
    let mut op = [0u8; 1];
    loop {
        if !online.load(Ordering::Relaxed) {
            return Err(io::Error::new(io::ErrorKind::NotConnected, "unplugged"));
        }
        match s.read(&mut op) {
            Ok(0) => return Ok(()),
            Ok(_) => {}
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                ) =>
            {
                st.tick(stats);
                continue;
            }
            Err(e) => return Err(e),
        }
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
                    g.last_points.extend(
                        data.as_chunks::<{ DacPoint::SIZE }>()
                            .0
                            .iter()
                            .map(|c| DacPoint::decode(c)),
                    );
                    let excess = g.last_points.len().saturating_sub(PREVIEW_WINDOW);
                    g.last_points.drain(..excess);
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
