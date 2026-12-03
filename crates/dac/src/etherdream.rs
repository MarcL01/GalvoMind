//! Blocking Ether Dream streamer over TCP.
//!
//! One instance per DAC, driven by a streamer task pinned to the real-time
//! core. Each command is answered synchronously; on a quiet LAN the round
//! trip is well under a millisecond.
//! TODO(phase-1): pipeline writes (don't wait for each ack) if profiling shows
//! the round trip matters at high point rates.

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::{Duration, Instant};

use ether_dream::{
    BufferEstimator, Command, DacPoint, DacStatus, LightEngineState, PlaybackState, Response,
    ResponseKind,
};
use laser_core::Point;

use crate::{DacError, DacInfo, LaserOutput, to_ether_dream};

/// Streaming parameters.
#[derive(Debug, Clone, Copy)]
pub struct StreamConfig {
    pub point_rate: u32,
    /// Buffer level to maintain. `points / point_rate` is the output latency
    /// (900 points at 30 kpps = 30 ms).
    pub target_buffer_points: u16,
    /// Start playback once this many points are queued.
    pub start_threshold: u16,
    pub connect_timeout: Duration,
}

impl Default for StreamConfig {
    fn default() -> Self {
        Self {
            point_rate: 30_000,
            target_buffer_points: 900,
            start_threshold: 600,
            connect_timeout: Duration::from_secs(2),
        }
    }
}

#[derive(Debug)]
pub struct EtherDreamOutput {
    info: DacInfo,
    cfg: StreamConfig,
    stream: TcpStream,
    estimator: BufferEstimator,
    last_status: Option<(DacStatus, Instant)>,
    wire: Vec<u8>,
    scratch: Vec<DacPoint>,
}

impl EtherDreamOutput {
    /// Connect, clear any e-stop left over from a previous session and prepare for streaming.
    ///
    /// # Errors
    /// [`DacError::NotPermitted`] for non-loopback addresses outside the
    /// firmware, network failures, or a DAC that refuses to prepare.
    pub fn connect(info: DacInfo, cfg: StreamConfig) -> Result<Self, DacError> {
        if !crate::output_permitted(info.addr) {
            return Err(DacError::NotPermitted(info.addr));
        }
        let stream = TcpStream::connect_timeout(
            &SocketAddr::new(info.addr, info.port),
            cfg.connect_timeout,
        )?;
        stream.set_nodelay(true)?;
        stream.set_read_timeout(Some(Duration::from_secs(1)))?;
        let mut out = Self {
            estimator: BufferEstimator::new(info.buffer_capacity),
            info,
            cfg,
            stream,
            last_status: None,
            wire: Vec::new(),
            scratch: Vec::new(),
        };
        let hello = out.read_response()?; // DAC greets us with a ping-style response.
        if hello.status.light_engine_state == LightEngineState::EmergencyStop {
            out.command(Command::ClearEmergencyStop)?;
        }
        if hello.status.playback_state != PlaybackState::Idle {
            out.command(Command::Stop)?;
        }
        out.command(Command::Prepare)?;
        Ok(out)
    }

    #[must_use]
    pub fn status(&self) -> Option<&DacStatus> {
        self.last_status.as_ref().map(|(s, _)| s)
    }

    fn read_response(&mut self) -> Result<Response, DacError> {
        let mut buf = [0u8; Response::SIZE];
        self.stream.read_exact(&mut buf)?;
        let r = Response::parse(&buf)?;
        self.estimator.on_status(&r.status);
        self.last_status = Some((r.status, Instant::now()));
        Ok(r)
    }

    fn check(r: &Response) -> Result<(), DacError> {
        match r.kind {
            ResponseKind::Ack => Ok(()),
            ResponseKind::NakStop => Err(DacError::EmergencyStop),
            kind => Err(DacError::Nak {
                kind,
                command: r.command,
            }),
        }
    }

    fn command(&mut self, c: Command) -> Result<Response, DacError> {
        let (bytes, len) = c.encode();
        self.stream.write_all(&bytes[..len])?;
        let r = self.read_response()?;
        Self::check(&r)?;
        Ok(r)
    }
}

impl LaserOutput for EtherDreamOutput {
    fn info(&self) -> &DacInfo {
        &self.info
    }

    fn writable(&mut self) -> usize {
        let micros = self
            .last_status
            .as_ref()
            .map_or(0, |(_, at)| at.elapsed().as_micros() as u64);
        usize::from(
            self.estimator
                .points_wanted(self.cfg.target_buffer_points, micros),
        )
    }

    fn write(&mut self, points: &[Point]) -> Result<(), DacError> {
        if points.is_empty() {
            return Ok(());
        }
        self.scratch.clear();
        self.scratch.extend(points.iter().map(to_ether_dream));
        self.wire.resize(3 + self.scratch.len() * DacPoint::SIZE, 0);
        let n =
            ether_dream::encode_data(&self.scratch, &mut self.wire).expect("buffer sized above");
        self.stream.write_all(&self.wire[..n])?;
        let r = self.read_response()?;
        match r.kind {
            // Estimator was slightly off; the fresh status re-syncs it. Dropping
            // these points is harmless (the next frame follows immediately).
            ResponseKind::NakFull => log::debug!(
                "{}: buffer full, dropped {} points",
                self.info.id,
                points.len()
            ),
            _ => Self::check(&r)?,
        }
        if r.status.playback_state == PlaybackState::Prepared
            && r.status.buffer_fullness >= self.cfg.start_threshold
        {
            self.command(Command::Begin {
                point_rate: self.cfg.point_rate,
            })?;
        }
        Ok(())
    }

    fn stop(&mut self) -> Result<(), DacError> {
        self.command(Command::Stop).map(|_| ())
    }
}
