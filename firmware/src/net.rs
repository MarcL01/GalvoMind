//! Two networks, two jobs:
//!
//! * **Ethernet (RJ45) = laser network.** Ether Dreams plug in directly or via
//!   a switch. The P4 runs a DHCP server on this interface (default
//!   192.168.77.1/24) so DACs get addresses with no router; discovery listens
//!   for their UDP broadcasts here. Deterministic, no Wi-Fi jitter on laser data.
//! * **Wi-Fi (ESP32-C6 via esp_hosted/SDIO) = control network.** Station mode
//!   on your LAN; serves the web suite. mDNS advertises `http://<hostname>.local`.
//!
//! TODO(phase-0): bring up EspEth (RMII, PHY address/pins from the Waveshare
//! schematic; `RmiiEthChipset::Generic` on IDF >= 5.4), static IP + DHCP server.
//! TODO(phase-0): EspWifi station using esp_wifi_remote; reconnect loop.
//! TODO(phase-2): mDNS, optional AP fallback for first-time setup.

use esp_idf_svc::eventloop::EspSystemEventLoop;
use esp_idf_svc::nvs::EspDefaultNvsPartition;

use crate::config::Config;

/// Keeps network drivers alive.
pub struct Net {
    _sysloop: EspSystemEventLoop,
    _nvs: EspDefaultNvsPartition,
}

pub fn start(cfg: &Config, sysloop: EspSystemEventLoop, nvs: EspDefaultNvsPartition) -> anyhow::Result<Net> {
    log::info!("net: wifi ssid '{}', hostname '{}'", cfg.wifi_ssid, cfg.hostname);
    Ok(Net { _sysloop: sysloop, _nvs: nvs })
}
