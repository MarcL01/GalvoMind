//! Ether Dream auto-discovery: listen for the once-per-second UDP broadcast.

use std::collections::HashMap;
use std::io;
use std::net::UdpSocket;
use std::time::{Duration, Instant};

use crate::{DacId, DacInfo, DacKind};

/// Passive discovery listener. Call [`Discovery::poll`] periodically.
#[derive(Debug)]
pub struct Discovery {
    socket: UdpSocket,
    seen: HashMap<DacId, (DacInfo, Instant)>,
    /// A DAC is forgotten if no broadcast arrives within this window.
    pub expiry: Duration,
}

impl Discovery {
    /// Listen on the standard broadcast port.
    ///
    /// # Errors
    /// Fails if the UDP port cannot be bound.
    pub fn bind() -> io::Result<Self> {
        Self::bind_port(ether_dream::BROADCAST_PORT)
    }

    /// # Errors
    /// Fails if the UDP port cannot be bound.
    pub fn bind_port(port: u16) -> io::Result<Self> {
        let socket = UdpSocket::bind(("0.0.0.0", port))?;
        Ok(Self {
            socket,
            seen: HashMap::new(),
            expiry: Duration::from_secs(3),
        })
    }

    /// Receive broadcasts for up to `timeout`. Returns `true` if the set of DACs changed.
    ///
    /// # Errors
    /// Socket errors other than timeouts.
    pub fn poll(&mut self, timeout: Duration) -> io::Result<bool> {
        let deadline = Instant::now() + timeout;
        let mut changed = false;
        let mut buf = [0u8; 64];
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                break;
            }
            self.socket.set_read_timeout(Some(left))?;
            match self.socket.recv_from(&mut buf) {
                Ok((n, from)) => {
                    let Ok(b) = ether_dream::Broadcast::parse(&buf[..n]) else {
                        continue;
                    };
                    if !crate::output_permitted(from.ip()) {
                        continue; // real DACs are invisible outside the firmware (ADR 0005)
                    }
                    let info = DacInfo {
                        id: DacId(b.mac_address),
                        kind: DacKind::EtherDream {
                            hw_revision: b.hw_revision,
                            sw_revision: b.sw_revision,
                        },
                        addr: from.ip(),
                        port: ether_dream::COMMAND_PORT,
                        buffer_capacity: b.buffer_capacity,
                        max_point_rate: b.max_point_rate,
                    };
                    let prev = self.seen.insert(info.id, (info.clone(), Instant::now()));
                    changed |= prev.is_none_or(|(old, _)| old != info);
                }
                Err(e)
                    if matches!(
                        e.kind(),
                        io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                    ) =>
                {
                    break;
                }
                Err(e) => return Err(e),
            }
        }
        let expiry = self.expiry;
        let before = self.seen.len();
        self.seen.retain(|_, (_, at)| at.elapsed() < expiry);
        Ok(changed || self.seen.len() != before)
    }

    /// Currently known DACs, sorted by id for stable UI ordering.
    #[must_use]
    pub fn dacs(&self) -> Vec<DacInfo> {
        let mut v: Vec<_> = self.seen.values().map(|(i, _)| i.clone()).collect();
        v.sort_by_key(|i| i.id);
        v
    }
}
