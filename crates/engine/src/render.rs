//! The render task: owns show state, renders frames, manages streamers.

use std::collections::HashSet;
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use audio_ai::ShowControl;
use dac::{DacId, DacInfo};
use laser_core::color::ColorCalibration;
use laser_core::{Point, blanking, safety};

use crate::{Command, EngineConfig, EngineStatus, FrameMailbox, Spawner, TaskRole, stream};

pub(crate) struct Renderer {
    cfg: EngineConfig,
    status: Arc<Mutex<EngineStatus>>,
    spawner: Arc<dyn Spawner>,
    mailbox: FrameMailbox,
    streaming: HashSet<DacId>,
    audio: ShowControl,
}

impl Renderer {
    pub(crate) fn new(
        cfg: EngineConfig,
        status: Arc<Mutex<EngineStatus>>,
        spawner: Arc<dyn Spawner>,
    ) -> Self {
        Self {
            cfg,
            status,
            spawner,
            mailbox: FrameMailbox::default(),
            streaming: HashSet::new(),
            audio: ShowControl::default(),
        }
    }

    pub(crate) fn run(mut self, cmds: &Receiver<Command>, dacs: &Receiver<DacInfo>) {
        let period = Duration::from_secs(1) / self.cfg.fps.max(1);
        let start = Instant::now();
        let mut next = Instant::now();
        loop {
            while let Ok(c) = cmds.try_recv() {
                self.apply(c);
            }
            while let Ok(d) = dacs.try_recv() {
                self.ensure_streamer(&d);
            }
            let pts = self.render(start.elapsed().as_secs_f32());
            self.mailbox.publish(pts);
            self.status.lock().expect("status").frames_rendered += 1;

            next += period;
            let now = Instant::now();
            if next > now {
                std::thread::sleep(next - now);
            } else {
                next = now; // overloaded: drop frames rather than spiral
            }
        }
    }

    fn apply(&mut self, c: Command) {
        let n = self.cfg.presets.len().max(1);
        let mut s = self.status.lock().expect("status");
        match c {
            Command::Play => s.playing = true,
            Command::Stop | Command::Blackout => s.playing = false,
            Command::TogglePlay => s.playing = !s.playing,
            Command::NextPreset => s.preset_index = (s.preset_index + 1) % n,
            Command::PrevPreset => s.preset_index = (s.preset_index + n - 1) % n,
            Command::SelectPreset(i) => s.preset_index = i.min(n - 1),
            Command::SetBrightness(b) => s.brightness = b.clamp(0.0, 1.0),
            Command::SetPresets(p) => {
                self.cfg.presets = p;
                s.preset_index = 0;
            }
            Command::Audio(a) => self.audio = a,
        }
        s.preset_name = self
            .cfg
            .presets
            .get(s.preset_index)
            .map(|p| p.name.clone())
            .unwrap_or_default();
    }

    fn render(&self, t: f32) -> Vec<Point> {
        let (playing, idx, brightness) = {
            let s = self.status.lock().expect("status");
            (s.playing, s.preset_index, s.brightness)
        };
        let Some(preset) = self.cfg.presets.get(idx).filter(|_| playing) else {
            // Keep streams alive with a short blanked loop at the centre.
            return vec![Point::blank(0.0, 0.0); 32];
        };
        let frame = show_engine::render(preset, t, &self.audio);
        let cal = ColorCalibration {
            master: brightness,
            ..ColorCalibration::default()
        };
        let mut pts: Vec<Point> = blanking::join(&frame, &self.cfg.blanking)
            .into_iter()
            .map(|p| cal.apply(p))
            .collect();
        safety::apply(&mut pts, &self.cfg.safety);
        if pts.is_empty() {
            pts = vec![Point::blank(0.0, 0.0); 32];
        }
        pts
    }

    fn ensure_streamer(&mut self, info: &DacInfo) {
        if !self.streaming.insert(info.id) {
            return;
        }
        log::info!("new DAC {} at {}", info.id, info.addr);
        let streamer = stream::Streamer::new(
            info.clone(),
            self.cfg.stream,
            self.mailbox.clone(),
            Arc::clone(&self.status),
        );
        let name = format!("dac-{}", info.id);
        if let Err(e) =
            self.spawner
                .spawn(&name, TaskRole::Stream, Box::new(move || streamer.run()))
        {
            log::error!("could not start streamer for {}: {e}", info.id);
            self.streaming.remove(&info.id);
        }
    }
}
