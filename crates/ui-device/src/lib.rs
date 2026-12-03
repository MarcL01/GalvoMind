//! The touchscreen UI, platform-agnostic.
//!
//! Platform glue (firmware or simulator) creates a [`DeviceUi`], pushes state
//! with [`apply`] and receives user intent as [`UiAction`]s via
//! [`connect_actions`]. Keeping the glue this thin is what makes the
//! simulator, the real display and the web mirror behave identically.

#[allow(clippy::all, clippy::pedantic, missing_debug_implementations)]
mod generated {
    slint::include_modules!();
}

pub use generated::DeviceUi;

pub const WIDTH: u32 = 240;
pub const HEIGHT: u32 = 320;

/// Everything the UI displays. Produced by the app state store.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct UiModel {
    pub playing: bool,
    pub preset_name: String,
    pub dac_online: u32,
    pub dac_total: u32,
    pub wifi_ok: bool,
    pub ip_address: String,
    pub audio_level: f32,
    pub brightness: f32,
}

/// User intent coming from the touchscreen (or the injected web touches).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum UiAction {
    TogglePlay,
    Blackout,
    NextPreset,
    PrevPreset,
    SetBrightness(f32),
}

/// Push state into the UI. Must be called on the UI thread.
pub fn apply(ui: &DeviceUi, m: &UiModel) {
    ui.set_playing(m.playing);
    ui.set_preset_name(m.preset_name.as_str().into());
    ui.set_dac_online(i32::try_from(m.dac_online).unwrap_or(i32::MAX));
    ui.set_dac_total(i32::try_from(m.dac_total).unwrap_or(i32::MAX));
    ui.set_wifi_ok(m.wifi_ok);
    ui.set_ip_address(m.ip_address.as_str().into());
    ui.set_audio_level(m.audio_level);
    ui.set_brightness(m.brightness);
}

/// Route all UI callbacks to a single handler.
pub fn connect_actions(ui: &DeviceUi, handler: impl Fn(UiAction) + Clone + 'static) {
    let h = handler.clone();
    ui.on_toggle_play(move || h(UiAction::TogglePlay));
    let h = handler.clone();
    ui.on_blackout(move || h(UiAction::Blackout));
    let h = handler.clone();
    ui.on_next_preset(move || h(UiAction::NextPreset));
    let h = handler.clone();
    ui.on_prev_preset(move || h(UiAction::PrevPreset));
    ui.on_brightness_changed(move |v| handler(UiAction::SetBrightness(v)));
}
