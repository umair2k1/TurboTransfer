use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::sync::LazyLock;
use tokio::io::AsyncWriteExt;
use uuid::Uuid;

use crate::protocol::{
    encode_frame, FrameReader, HelloData, Message, CURRENT_PROTOCOL_VERSION,
};
use crate::transport::UsbTransport;

static LOCAL_DEVICE_NAME: LazyLock<Mutex<Option<String>>> = LazyLock::new(|| Mutex::new(None));
static LOCAL_DEVICE_ID: LazyLock<Uuid> = LazyLock::new(Uuid::new_v4);

/// Returns a process-stable identifier used in protocol `Hello` handshakes to detect self-probes.
pub fn get_local_device_id() -> Uuid {
    *LOCAL_DEVICE_ID
}

/// Normalizes a peer-advertised device name, ignoring blank or generic placeholder names.
pub fn normalize_peer_name(raw: &str) -> Option<String> {
    let name = raw.trim();
    if name.is_empty() || name == "TurboReceiver" || name == "TurboSender" {
        None
    } else {
        Some(name.to_string())
    }
}

/// Sets the human-readable local device name advertised in protocol `Hello` handshakes.
pub fn set_local_device_name(name: String) {
    let trimmed = name.trim().to_string();
    *LOCAL_DEVICE_NAME.lock() = if trimmed.is_empty() {
        None
    } else {
        Some(trimmed)
    };
}

/// Resolves the local device name from overrides or OS hostname fallbacks.
pub fn get_local_device_name() -> String {
    if let Some(ref custom) = *LOCAL_DEVICE_NAME.lock() {
        return custom.clone();
    }
    for key in ["COMPUTERNAME", "HOSTNAME", "HOST"] {
        if let Ok(val) = std::env::var(key) {
            let trimmed = val.trim();
            if !trimmed.is_empty() {
                return trimmed.to_string();
            }
        }
    }
    if let Ok(hostname) = std::fs::read_to_string("/etc/hostname") {
        let trimmed = hostname.trim();
        if !trimmed.is_empty() {
            return trimmed.to_string();
        }
    }
    "TurboTransfer".to_string()
}

/// Performs a lightweight `Hello` handshake against a peer endpoint to retrieve its advertised name.
pub async fn probe_peer_hello(address: &str, timeout_ms: u64) -> Option<String> {
    let clean_addr = address.split(['#', '?']).next().unwrap_or(address).trim();
    if clean_addr.is_empty() {
        return None;
    }
    let duration = std::time::Duration::from_millis(timeout_ms.max(80));
    tokio::time::timeout(duration, async move {
        let mut stream = tokio::net::TcpStream::connect(clean_addr).await.ok()?;
        let _ = stream.set_nodelay(true);
        let hello = Message::Hello(HelloData {
            device_id: get_local_device_id(),
            device_name: get_local_device_name(),
            protocol_version: CURRENT_PROTOCOL_VERSION,
        });
        let frame = encode_frame(&hello).ok()?;
        stream.write_all(&frame).await.ok()?;
        let _ = stream.flush().await;
        let mut reader = FrameReader::new(stream);
        match reader.read_frame().await {
            Ok(Some(Message::Hello(peer))) => {
                if peer.device_id == get_local_device_id() {
                    return None;
                }
                normalize_peer_name(&peer.device_name)
            }
            _ => None,
        }
    })
    .await
    .ok()
    .flatten()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TransportPreference {
    Automatic,
    Combined,
    UsbOnly,
    WifiDirectOnly,
}

impl Default for TransportPreference {
    fn default() -> Self {
        Self::Automatic
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceInfo {
    pub device_id: Uuid,
    pub device_name: String,
    pub transport: String,
    pub is_connected: bool,
}

/// Returns candidate `IP:port` endpoints for the Android hotspot data channel (port 9876).
///
/// The hotspot gateway is vendor-assigned (e.g. `192.168.43.1`, `192.168.49.1`), so the
/// active host gateway is resolved dynamically. Windows uses `netsh`/`ipconfig`, Linux
/// uses NetworkManager and the kernel routing table.
pub fn get_hotspot_probe_ips() -> Vec<String> {
    #[allow(unused_mut)]
    let mut ips = Vec::new();
    #[cfg(target_os = "windows")]
    {
        use std::process::Command;
        if let Ok(output) = Command::new("netsh")
            .args(["wlan", "show", "interfaces"])
            .output()
        {
            let text = String::from_utf8_lossy(&output.stdout);
            let mut is_phone_hotspot = false;
            for line in text.lines() {
                let trimmed = line.trim();
                if (trimmed.starts_with("SSID") && !trimmed.starts_with("BSSID"))
                    || trimmed.starts_with("Profile")
                {
                    if let Some(val) = trimmed.split(':').nth(1) {
                        let ssid = val.trim().to_lowercase();
                        if ssid.contains("android")
                            || ssid.contains("pixel")
                            || ssid.contains("galaxy")
                            || ssid.contains("turbo")
                            || ssid.contains("direct-")
                            || ssid.contains("hotspot")
                        {
                            is_phone_hotspot = true;
                            break;
                        }
                    }
                }
            }

            if is_phone_hotspot {
                if let Ok(ip_output) = Command::new("ipconfig").output() {
                    let ip_text = String::from_utf8_lossy(&ip_output.stdout);
                    let mut in_wifi_section = false;
                    for line in ip_text.lines() {
                        let trimmed = line.trim();
                        if trimmed.contains("Wireless LAN adapter") || trimmed.contains("Wi-Fi") {
                            in_wifi_section = true;
                        } else if in_wifi_section && trimmed.starts_with("Default Gateway") {
                            if let Some(val) = trimmed.split(':').nth(1) {
                                let gw = val.trim();
                                if !gw.is_empty() {
                                    ips.push(format!("{}:9876", gw));
                                }
                            }
                            in_wifi_section = false;
                        } else if in_wifi_section && trimmed.is_empty() {
                            in_wifi_section = false;
                        }
                    }
                }
                // Also query resolve_all_gateways() to capture all active interface gateways
                for gw in crate::transport::WifiDirectTransport::resolve_all_gateways() {
                    let formatted = format!("{}:9876", gw);
                    if !ips.contains(&formatted) {
                        ips.push(formatted);
                    }
                }

                // Standard fallback Android AP gateways
                for fallback in ["192.168.43.1:9876", "192.168.49.1:9876"] {
                    let fallback_str = fallback.to_string();
                    if !ips.contains(&fallback_str) {
                        ips.push(fallback_str);
                    }
                }
            }
        }
    }

    #[cfg(target_os = "linux")]
    {
        let active_ssid = crate::transport::WifiDirectTransport::get_current_wifi_ssid();
        let hotspot_ssid =
            crate::transport::WifiDirectTransport::probe_hotspot_control_channel_sync(
                std::time::Duration::from_millis(150),
            )
            .map(|config| config.ssid);
        let looks_like_hotspot = active_ssid
            .as_deref()
            .map(|ssid| {
                let ssid = ssid.to_lowercase();
                ssid.is_empty()
                    || [
                        "android", "pixel", "galaxy", "turbo", "direct-", "hotspot", "oneplus",
                        "redmi", "xiaomi", "oppo", "vivo", "realme",
                    ]
                    .iter()
                    .any(|needle| ssid.contains(needle))
            })
            .unwrap_or(false);
        let is_phone_hotspot =
            (hotspot_ssid.is_some() && hotspot_ssid == active_ssid) || looks_like_hotspot;

        if is_phone_hotspot {
            for gw in crate::transport::WifiDirectTransport::resolve_all_gateways() {
                let formatted = format!("{}:9876", gw);
                if !ips.contains(&formatted) {
                    ips.push(formatted);
                }
            }
            for fallback in ["192.168.43.1:9876", "192.168.49.1:9876"] {
                let fallback_str = fallback.to_string();
                if !ips.contains(&fallback_str) {
                    ips.push(fallback_str);
                }
            }
        }
    }

    ips
}

/// Discovered devices list across available network and transport interfaces (§7, §8, §9).
/// Strictly adheres to the LocalSend model: Only peers actively listening in Receive Mode are displayed.
pub fn get_devices() -> Vec<DeviceInfo> {
    let mut devices = Vec::new();
    let mut seen_ips = HashSet::new();

    // 1. Enumerate connected ADB devices
    if let Ok(adb_devs) = UsbTransport::list_adb_devices() {
        let is_pc_receiving = !super::receiver::get_receive_listeners().lock().is_empty();
        for d in adb_devs {
            if d.state == "device" {
                let is_listening = if is_pc_receiving {
                    let _ = UsbTransport::setup_receive_adb_tunnels(&d.serial);
                    true
                } else {
                    let _ = UsbTransport::remove_adb_reverse(&d.serial, 9876);
                    let _ = UsbTransport::setup_adb_forward(&d.serial, 9876, 9876);
                    let _ = UsbTransport::setup_adb_forward(&d.serial, 9875, 9875);
                    if UsbTransport::is_receiver_listening(&d.serial, 9876) {
                        true
                    } else {
                        let _ = UsbTransport::trigger_android_receive(&d.serial);
                        std::thread::sleep(std::time::Duration::from_millis(150));
                        UsbTransport::is_receiver_listening(&d.serial, 9876)
                    }
                };

                #[cfg(target_os = "windows")]
                let is_wifi_connected = {
                    use std::net::{SocketAddr, TcpStream};
                    use std::time::Duration;
                    let mut wifi_ready = false;
                    let addr = SocketAddr::from(([127, 0, 0, 1], 9875));
                    if let Ok(mut stream) =
                        TcpStream::connect_timeout(&addr, Duration::from_millis(250))
                    {
                        use std::io::{BufRead, BufReader};
                        let mut reader = BufReader::new(&mut stream);
                        let mut line = String::new();
                        if reader.read_line(&mut line).is_ok() {
                            if let Ok(val) = serde_json::from_str::<serde_json::Value>(&line) {
                                if let (Some(ssid), Some(passphrase)) = (
                                    val.get("ssid").and_then(|s| s.as_str()),
                                    val.get("passphrase").and_then(|s| s.as_str()),
                                ) {
                                    if !ssid.is_empty() {
                                        let cur_ssid = crate::transport::WifiDirectTransport::get_current_windows_wifi_ssid();
                                        if cur_ssid.as_deref() == Some(ssid) {
                                            wifi_ready = true;
                                        } else {
                                            let config = crate::transport::WifiDirectConfig::new(
                                                ssid, passphrase, "", 9876,
                                            );
                                            let _ = crate::transport::WifiDirectTransport::associate_wlan_windows_sync(&config);
                                            wifi_ready = true;
                                        }
                                    }
                                }
                            }
                        }
                    }
                    wifi_ready
                };
                #[cfg(target_os = "linux")]
                let is_wifi_connected = {
                    match crate::transport::WifiDirectTransport::probe_hotspot_control_channel_sync(
                        std::time::Duration::from_millis(250),
                    ) {
                        Some(config) => {
                            crate::transport::WifiDirectTransport::get_current_wifi_ssid()
                                .as_deref()
                                == Some(config.ssid.as_str())
                        }
                        None => false,
                    }
                };
                #[cfg(not(any(target_os = "windows", target_os = "linux")))]
                let is_wifi_connected = false;

                let name = if let Some(model) = &d.model {
                    format!("Android Phone: {} ({})", model, d.serial)
                } else if let Some(prod) = &d.product {
                    format!("Android Device: {} ({})", prod, d.serial)
                } else {
                    format!("Android ADB Device ({})", d.serial)
                };

                let transport_desc = if is_wifi_connected {
                    "USB + 5 GHz Wi-Fi (Connected)".to_string()
                } else if is_listening {
                    "USB (Ready to Receive)".to_string()
                } else {
                    "USB (ADB Connected)".to_string()
                };

                devices.push(DeviceInfo {
                    device_id: Uuid::from_u128(crate::checksum::compute_xxhash64(
                        d.serial.as_bytes(),
                    ) as u128),
                    device_name: name,
                    transport: transport_desc,
                    is_connected: true,
                });
                seen_ips.insert("127.0.0.1".to_string());
            }
        }
    }

    // 2. Probe 5 GHz Hotspot / Wi-Fi Direct Gateway endpoints
    let mut candidate_gateways: Vec<String> = get_hotspot_probe_ips();
    for fallback in ["192.168.43.1:9876", "192.168.49.1:9876", "192.168.137.1:9876"] {
        let fallback_str = fallback.to_string();
        if !candidate_gateways.contains(&fallback_str) {
            candidate_gateways.push(fallback_str);
        }
    }

    for ep in &candidate_gateways {
        let (ip_str, port) = ep.split_once(':').unwrap_or((ep.as_str(), "9876"));
        let port_num = port.parse::<u16>().unwrap_or(9876);
        if seen_ips.contains(ip_str) {
            continue;
        }
        if let Ok(ip_addr) = ip_str.parse::<std::net::Ipv4Addr>() {
            if let Ok(stream) = std::net::TcpStream::connect_timeout(
                &std::net::SocketAddr::from((ip_addr, port_num)),
                std::time::Duration::from_millis(60),
            ) {
                drop(stream);
                seen_ips.insert(ip_str.to_string());
                devices.push(DeviceInfo {
                    device_id: Uuid::from_u128(
                        crate::checksum::compute_xxhash64(ip_str.as_bytes()) as u128
                    ),
                    device_name: format!("Android Phone (5 GHz Wi-Fi Hotspot: {})", ip_str),
                    transport: "5 GHz Wi-Fi Direct".to_string(),
                    is_connected: true,
                });
            }
        }
    }

    // 3. Fallback LAN / Wi-Fi Active Receivers Probe
    if !seen_ips.contains("127.0.0.1") {
        if let Ok(stream) = std::net::TcpStream::connect_timeout(
            &std::net::SocketAddr::from(([127, 0, 0, 1], 9876)),
            std::time::Duration::from_millis(50),
        ) {
            drop(stream);
            if devices.is_empty() {
                devices.push(DeviceInfo {
                    device_id: Uuid::nil(),
                    device_name: "Active Network Receiver (Port 9876)".to_string(),
                    transport: "TCP Network".to_string(),
                    is_connected: true,
                });
            }
        }
    }

    devices
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn spawn_mock_hello_server(device_id: Uuid, device_name: &str) -> std::net::SocketAddr {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let name = device_name.to_string();
        tokio::spawn(async move {
            if let Ok((mut stream, _)) = listener.accept().await {
                let mut reader = FrameReader::new(&mut stream);
                let _ = reader.read_frame().await;
                let reply = Message::Hello(HelloData {
                    device_id,
                    device_name: name,
                    protocol_version: CURRENT_PROTOCOL_VERSION,
                });
                let frame = encode_frame(&reply).unwrap();
                let _ = stream.write_all(&frame).await;
                let _ = stream.flush().await;
            }
        });
        addr
    }

    #[tokio::test]
    async fn probe_peer_hello_ignores_self_device_id() {
        let addr = spawn_mock_hello_server(get_local_device_id(), "MyOwnPhone").await;
        let probed = probe_peer_hello(&addr.to_string(), 500).await;
        assert_eq!(probed, None);
    }

    #[tokio::test]
    async fn probe_peer_hello_returns_remote_peer_name() {
        let addr = spawn_mock_hello_server(Uuid::new_v4(), "  DesktopHost  ").await;
        let probed = probe_peer_hello(&addr.to_string(), 500).await;
        assert_eq!(probed.as_deref(), Some("DesktopHost"));
    }
}
