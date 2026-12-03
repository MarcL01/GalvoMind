//! Real DACs are reserved for the ESP32 firmware (ADR 0005).

use std::net::{IpAddr, Ipv4Addr};

use dac::etherdream::{EtherDreamOutput, StreamConfig};
use dac::{DacError, DacId, DacInfo, DacKind, output_permitted};

#[test]
fn desktop_builds_only_reach_loopback() {
    assert!(output_permitted(IpAddr::V4(Ipv4Addr::LOCALHOST)));
    assert!(!output_permitted(IpAddr::V4(Ipv4Addr::new(
        192, 168, 77, 20
    ))));

    let real = DacInfo {
        id: DacId([0; 6]),
        kind: DacKind::EtherDream {
            hw_revision: 0,
            sw_revision: 0,
        },
        // TEST-NET-1: refused before any packet is sent.
        addr: IpAddr::V4(Ipv4Addr::new(192, 0, 2, 10)),
        port: ether_dream::COMMAND_PORT,
        buffer_capacity: 1800,
        max_point_rate: 100_000,
    };
    let err = EtherDreamOutput::connect(real, StreamConfig::default()).unwrap_err();
    assert!(matches!(err, DacError::NotPermitted(_)), "{err}");
}
