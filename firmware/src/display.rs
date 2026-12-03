//! Slint on the 2" ST7789 (SPI) + CST816D touch (I2C), plus the web mirror.
//!
//! The UI renders into a full 240x320 RGB565 framebuffer in PSRAM using
//! Slint's software renderer with `ReusedBuffer`, so each frame yields a dirty
//! region. That region is (1) pushed to the LCD over SPI and (2) encoded with
//! `api_types::display::encode_rect` for every subscribed browser. Remote
//! touches arrive as [`RemoteTouch`] and are dispatched into the *same*
//! window as physical touches, so the web view is the real UI, not a copy.
//!
//! TODO(phase-1): SPI + ST7789 init (mipidsi or esp_lcd), CST816D driver,
//! backlight PWM, pin map in docs/hardware.md.

use std::rc::Rc;
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use esp_idf_svc::hal::peripherals::Peripherals;
use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType, Rgb565Pixel};
use slint::platform::{Platform, PointerEventButton, WindowAdapter, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, PhysicalSize};
use ui_device::{DeviceUi, HEIGHT, UiAction, UiModel, WIDTH};

/// A touch injected from the web display page.
#[derive(Debug, Clone, Copy)]
pub struct RemoteTouch {
    pub x: u16,
    pub y: u16,
    pub phase: api_types::TouchPhase,
}

/// Fan-out of encoded dirty rectangles to WebSocket clients.
#[derive(Debug, Clone, Default)]
pub struct MirrorHub {
    /// Latest encoded rects since last drain. TODO(phase-1): per-client queues.
    pending: Arc<Mutex<Vec<Vec<u8>>>>,
    /// Full frame for newly connected clients.
    full: Arc<Mutex<Vec<u16>>>,
}

impl MirrorHub {
    fn publish(&self, msg: Vec<u8>, frame: &[Rgb565Pixel]) {
        let mut p = self.pending.lock().expect("mirror");
        if p.len() < 32 {
            p.push(msg);
        }
        let mut f = self.full.lock().expect("mirror");
        f.clear();
        f.extend(frame.iter().map(|px| px.0));
    }
}

struct EspPlatform {
    window: Rc<MinimalSoftwareWindow>,
    start: Instant,
}

impl Platform for EspPlatform {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        Ok(self.window.clone())
    }
    fn duration_since_start(&self) -> Duration {
        self.start.elapsed()
    }
}

pub fn run(_peripherals: Peripherals, engine: engine::EngineHandle, mirror: &MirrorHub, remote: &Receiver<RemoteTouch>) -> anyhow::Result<()> {
    let window = MinimalSoftwareWindow::new(RepaintBufferType::ReusedBuffer);
    window.set_size(PhysicalSize::new(WIDTH, HEIGHT));
    slint::platform::set_platform(Box::new(EspPlatform { window: window.clone(), start: Instant::now() }))
        .map_err(|e| anyhow::anyhow!("{e:?}"))?;

    let ui = DeviceUi::new()?;
    {
        let engine = engine.clone();
        ui_device::connect_actions(&ui, move |a| {
            engine.send(match a {
                UiAction::TogglePlay => engine::Command::TogglePlay,
                UiAction::Blackout => engine::Command::Blackout,
                UiAction::NextPreset => engine::Command::NextPreset,
                UiAction::PrevPreset => engine::Command::PrevPreset,
                UiAction::SetBrightness(v) => engine::Command::SetBrightness(v),
            });
        });
    }
    ui.show()?;

    let mut fb = vec![Rgb565Pixel(0); (WIDTH * HEIGHT) as usize]; // lands in PSRAM
    let mut last_model = UiModel::default();
    loop {
        // State -> UI (cheap: only when something changed).
        let s = engine.status();
        let model = UiModel {
            playing: s.playing,
            preset_name: s.preset_name,
            dac_online: s.dacs.iter().filter(|d| d.connected).count() as u32,
            dac_total: s.dacs.len() as u32,
            wifi_ok: false, // TODO from net
            ip_address: String::new(),
            audio_level: 0.0,
            brightness: s.brightness,
        };
        if model != last_model {
            ui_device::apply(&ui, &model);
            last_model = model;
        }

        // Input: physical touch (TODO: CST816D) and remote touches, same path.
        while let Ok(t) = remote.try_recv() {
            let position = LogicalPosition::new(f32::from(t.x), f32::from(t.y));
            let ev = match t.phase {
                api_types::TouchPhase::Down => WindowEvent::PointerPressed { position, button: PointerEventButton::Left },
                api_types::TouchPhase::Move => WindowEvent::PointerMoved { position },
                api_types::TouchPhase::Up => WindowEvent::PointerReleased { position, button: PointerEventButton::Left },
            };
            window.try_dispatch_event(ev)?;
        }

        slint::platform::update_timers_and_animations();
        window.draw_if_needed(|renderer| {
            let region = renderer.render(&mut fb, WIDTH as usize);
            let (o, sz) = (region.bounding_box_origin(), region.bounding_box_size());
            if sz.width == 0 || sz.height == 0 {
                return;
            }
            let (x, y, w, h) = (o.x as usize, o.y as usize, sz.width as usize, sz.height as usize);
            let mut rect = Vec::with_capacity(w * h);
            for row in y..y + h {
                rect.extend(fb[row * WIDTH as usize + x..row * WIDTH as usize + x + w].iter().map(|p| p.0));
            }
            // TODO(phase-1): lcd.draw_rect(x, y, w, h, &rect) via SPI DMA.
            mirror.publish(api_types::display::encode_rect(x as u16, y as u16, w as u16, h as u16, &rect), &fb);
        });

        if !window.has_active_animations() {
            std::thread::sleep(Duration::from_millis(16));
        }
    }
}
