//! Per-DAC streamer task.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use dac::etherdream::{EtherDreamOutput, StreamConfig};
use dac::{DacInfo, LaserOutput};
use laser_core::Point;

use crate::{DacState, EngineStatus, FrameMailbox};

pub(crate) struct Streamer {
    info: DacInfo,
    cfg: StreamConfig,
    mailbox: FrameMailbox,
    status: Arc<Mutex<EngineStatus>>,
}

impl Streamer {
    pub(crate) fn new(
        info: DacInfo,
        cfg: StreamConfig,
        mailbox: FrameMailbox,
        status: Arc<Mutex<EngineStatus>>,
    ) -> Self {
        Self {
            info,
            cfg,
            mailbox,
            status,
        }
    }

    fn update(&self, f: impl FnOnce(&mut DacState)) {
        let mut s = self.status.lock().expect("status");
        let idx = s
            .dacs
            .iter()
            .position(|d| d.info.id == self.info.id)
            .unwrap_or_else(|| {
                s.dacs.push(DacState {
                    info: self.info.clone(),
                    connected: false,
                    buffer_fullness: 0,
                    reconnects: 0,
                });
                s.dacs.len() - 1
            });
        f(&mut s.dacs[idx]);
    }

    pub(crate) fn run(self) {
        loop {
            match EtherDreamOutput::connect(self.info.clone(), self.cfg) {
                Ok(out) => {
                    self.update(|d| d.connected = true);
                    if let Err(e) = self.stream(out) {
                        log::warn!("{}: stream error: {e}", self.info.id);
                    }
                }
                Err(e @ dac::DacError::NotPermitted(_)) => {
                    log::error!("{}: {e}", self.info.id);
                    return;
                }
                Err(e) => log::warn!("{}: connect failed: {e}", self.info.id),
            }
            self.update(|d| {
                d.connected = false;
                d.reconnects += 1;
            });
            std::thread::sleep(Duration::from_secs(1));
        }
    }

    fn stream(&self, mut out: EtherDreamOutput) -> Result<(), dac::DacError> {
        let (mut seq, mut frame) = self.mailbox.latest();
        let mut cursor = 0usize;
        let mut chunk: Vec<Point> = Vec::with_capacity(512);
        loop {
            let mut want = out.writable();
            if want > 0 {
                chunk.clear();
                while want > 0 {
                    if cursor >= frame.len() {
                        // Loop boundary: swap to the newest frame if there is one.
                        let (s, f) = self.mailbox.latest();
                        if s != seq {
                            (seq, frame) = (s, f);
                        }
                        cursor = 0;
                        if frame.is_empty() {
                            break;
                        }
                    }
                    let take = want.min(frame.len() - cursor);
                    chunk.extend_from_slice(&frame[cursor..cursor + take]);
                    cursor += take;
                    want -= take;
                }
                out.write(&chunk)?;
                if let Some(st) = out.status() {
                    let fullness = st.buffer_fullness;
                    self.update(|d| d.buffer_fullness = fullness);
                }
            }
            std::thread::sleep(Duration::from_millis(1));
        }
    }
}
