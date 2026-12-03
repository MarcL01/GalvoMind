//! Build-time configuration from environment variables (see `env.example`).
//! Phase 2 moves these into NVS so they can be changed from the touchscreen
//! or web UI without reflashing.

macro_rules! env_or {
    ($key:literal, $default:literal) => {
        match option_env!($key) {
            Some(v) => v,
            None => $default,
        }
    };
}

#[derive(Debug, Clone, Copy)]
pub struct Config {
    pub wifi_ssid: &'static str,
    pub wifi_psk: &'static str,
    /// Unlocks control in the web UI. Never sent over the network (see docs/security.md).
    pub control_password: &'static str,
    /// mDNS name: http://<hostname>.local
    pub hostname: &'static str,
}

pub const CONFIG: Config = Config {
    wifi_ssid: env_or!("LASER_WIFI_SSID", ""),
    wifi_psk: env_or!("LASER_WIFI_PSK", ""),
    control_password: env_or!("LASER_CONTROL_PASSWORD", "change-me"),
    hostname: env_or!("LASER_HOSTNAME", "laser"),
};
