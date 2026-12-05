use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::protocol::{Message, ProtocolError};

pub mod stream;
pub mod tcp;
pub mod usb;
pub mod vectored;
pub mod wifi_direct;

pub use stream::StreamTransport;
pub use tcp::{TcpListenerTransport, TcpTransport};
pub use usb::{AdbDeviceInfo, UsbTransport, UsbTransportConfig};
pub use vectored::write_all_vectored;
pub use wifi_direct::{WifiDirectConfig, WifiDirectTransport};

/// Discriminator for active physical or virtual transport types (§2, §8, §9).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TransportKind {
    Tcp,
    Usb,
    WifiDirect,
}

impl std::fmt::Display for TransportKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            TransportKind::Tcp => write!(f, "TCP"),
            TransportKind::Usb => write!(f, "USB"),
            TransportKind::WifiDirect => write!(f, "Wi-Fi Direct"),
        }
    }
}

/// Operational connectivity status for a transport channel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TransportStatus {
    Connected,
    Connecting,
    Disconnected,
    Failed,
}

impl std::fmt::Display for TransportStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            TransportStatus::Connected => write!(f, "Connected"),
            TransportStatus::Connecting => write!(f, "Connecting"),
            TransportStatus::Disconnected => write!(f, "Disconnected"),
            TransportStatus::Failed => write!(f, "Failed"),
        }
    }
}

/// Errors surfaced by a transport layer, suitable for scheduler retry logic (§10.3).
#[derive(Error, Debug)]
pub enum TransportError {
    #[error("Transport disconnected: {0}")]
    Disconnected(String),

    #[error("Transport connection timeout: {0}")]
    Timeout(String),

    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Protocol error: {0}")]
    Protocol(#[from] ProtocolError),

    #[error("Transport error: {0}")]
    Other(String),
}

/// Shared abstraction implemented by all TurboTransfer transport backends (§8, §9).
///
/// Both Wi-Fi Direct and USB transports describe themselves as "a plain TCP socket once
/// the tunnel/group is up, same framing as §6.1." This trait captures that shared contract.
#[async_trait]
pub trait Transport: Send + Sync {
    /// Returns the physical or virtual category of this transport.
    fn kind(&self) -> TransportKind;

    /// Returns the current connectivity status.
    fn status(&self) -> TransportStatus;

    /// Helper indicating whether the transport is currently ready for frame transmission.
    fn is_connected(&self) -> bool {
        self.status() == TransportStatus::Connected
    }

    /// Total payload and framing bytes sent through this transport.
    fn bytes_sent(&self) -> u64;

    /// Total payload and framing bytes received through this transport.
    fn bytes_received(&self) -> u64;

    /// Transmits a protocol frame over the transport channel.
    async fn send_frame(&mut self, msg: &Message) -> Result<(), TransportError>;

    /// Receives the next protocol frame from the transport channel.
    /// Returns `Ok(None)` if the connection reached EOF cleanly.
    async fn receive_frame(&mut self) -> Result<Option<Message>, TransportError>;

    /// Gracefully closes or shuts down the transport channel.
    async fn close(&mut self) -> Result<(), TransportError>;

    /// Splits the transport into decoupled write and read halves for concurrent full-duplex operation (§10).
    fn split_boxed(
        self: Box<Self>,
    ) -> Result<(Box<dyn TransportWriteHalf>, Box<dyn TransportReadHalf>), TransportError>;
}

/// Write half of a decoupled full-duplex transport channel (§8, §9).
#[async_trait]
pub trait TransportWriteHalf: Send + Sync {
    /// Transmits a protocol frame over the transport write channel.
    async fn send_frame(&mut self, msg: &Message) -> Result<(), TransportError>;

    /// Gracefully closes or shuts down the transport write channel.
    async fn close(&mut self) -> Result<(), TransportError>;

    /// Total payload and framing bytes sent through this write half.
    fn bytes_sent(&self) -> u64;
}

/// Read half of a decoupled full-duplex transport channel (§8, §9).
#[async_trait]
pub trait TransportReadHalf: Send + Sync {
    /// Receives the next protocol frame from the transport read channel.
    /// Returns `Ok(None)` if the connection reached EOF cleanly.
    async fn receive_frame(&mut self) -> Result<Option<Message>, TransportError>;

    /// Total payload and framing bytes received through this read half.
    fn bytes_received(&self) -> u64;
}
#[async_trait]
impl Transport for Box<dyn Transport> {
    fn kind(&self) -> TransportKind {
        (**self).kind()
    }

    fn status(&self) -> TransportStatus {
        (**self).status()
    }

    fn bytes_sent(&self) -> u64 {
        (**self).bytes_sent()
    }

    fn bytes_received(&self) -> u64 {
        (**self).bytes_received()
    }

    async fn send_frame(&mut self, msg: &Message) -> Result<(), TransportError> {
        (**self).send_frame(msg).await
    }

    async fn receive_frame(&mut self) -> Result<Option<Message>, TransportError> {
        (**self).receive_frame().await
    }

    async fn close(&mut self) -> Result<(), TransportError> {
        (**self).close().await
    }

    fn split_boxed(
        self: Box<Self>,
    ) -> Result<(Box<dyn TransportWriteHalf>, Box<dyn TransportReadHalf>), TransportError> {
        (*self).split_boxed()
    }
}

fn normalize_ip(ip: std::net::IpAddr) -> std::net::IpAddr {
    match ip {
        std::net::IpAddr::V6(v6) => v6
            .to_ipv4_mapped()
            .map(std::net::IpAddr::V4)
            .unwrap_or(std::net::IpAddr::V6(v6)),
        other => other,
    }
}

/// Returns true if the IP belongs to loopback or legacy hardcoded USB tethering ranges.
pub fn is_usb_ip(ip: std::net::IpAddr) -> bool {
    let ip = normalize_ip(ip);
    if ip.is_loopback() {
        return true;
    }
    match ip {
        std::net::IpAddr::V4(v4) => {
            let [a, b, c, _] = v4.octets();
            (a == 10 && (b == 125 || b == 104)) || (a == 192 && b == 168 && c == 42)
        }
        std::net::IpAddr::V6(_) => false,
    }
}

/// Returns true if an endpoint string refers to a loopback host (IPv4 or IPv6).
pub fn is_loopback_endpoint(endpoint: &str) -> bool {
    let clean = endpoint
        .trim()
        .split(['#', '?'])
        .next()
        .unwrap_or("")
        .trim();
    if let Ok(sock) = clean.parse::<std::net::SocketAddr>() {
        return normalize_ip(sock.ip()).is_loopback();
    }
    if let Ok(ip) = clean.parse::<std::net::IpAddr>() {
        return normalize_ip(ip).is_loopback();
    }
    let host = clean
        .strip_prefix('[')
        .and_then(|s| s.split(']').next())
        .or_else(|| clean.split(':').next())
        .unwrap_or(clean);
    host.eq_ignore_ascii_case("localhost") || host == "127.0.0.1"
}

/// Returns true if an explicit target address string denotes a USB transport endpoint.
pub fn is_usb_endpoint_hint(endpoint: &str) -> bool {
    let trimmed = endpoint.trim();
    if trimmed.eq_ignore_ascii_case("usb")
        || trimmed
            .split_once(['#', '?'])
            .is_some_and(|(_, tag)| tag.to_ascii_lowercase().contains("usb"))
    {
        return true;
    }
    let clean = trimmed.split(['#', '?']).next().unwrap_or(trimmed).trim();
    if let Ok(sock) = clean.parse::<std::net::SocketAddr>() {
        return is_usb_ip(sock.ip());
    }
    if let Ok(ip) = clean.parse::<std::net::IpAddr>() {
        return is_usb_ip(ip);
    }
    is_loopback_endpoint(clean)
}

/// Returns true if an OS interface name follows standard USB RNDIS/NCM/ECM naming conventions.
pub fn is_usb_interface_name(iface_name: &str) -> bool {
    let lower = iface_name.trim().to_ascii_lowercase();
    lower.starts_with("rndis")
        || lower.starts_with("usb")
        || lower.starts_with("ncm")
        || lower.starts_with("ecm")
}

/// Returns true if an OS interface name belongs to a Wi-Fi / SoftAP / P2P wireless adapter.
pub fn is_wifi_interface_name(iface_name: &str) -> bool {
    let lower = iface_name.trim().to_ascii_lowercase();
    lower.starts_with("wlan")
        || lower.starts_with("p2p")
        || lower.starts_with("ap")
        || lower.starts_with("softap")
        || lower.starts_with("swlan")
        || lower.starts_with("wigig")
        || lower.contains("wifi")
}

/// Returns true if a Linux sysfs `device/driver` symlink path belongs to a USB tethering driver.
pub fn is_usb_sysfs_driver(driver_target: &str) -> bool {
    let driver_name = driver_target
        .trim()
        .trim_end_matches('/')
        .rsplit('/')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    matches!(
        driver_name.as_str(),
        "rndis_host" | "cdc_ether" | "cdc_ncm" | "cdc_eem" | "cdc_mbim" | "ipheth"
    )
}

#[cfg(unix)]
fn lookup_interface_name_for_local_ip(target: std::net::IpAddr) -> Option<String> {
    let target = normalize_ip(target);
    let mut ifap: *mut libc::ifaddrs = std::ptr::null_mut();
    if unsafe { libc::getifaddrs(&mut ifap) } != 0 || ifap.is_null() {
        return None;
    }
    struct IfaddrsGuard(*mut libc::ifaddrs);
    impl Drop for IfaddrsGuard {
        fn drop(&mut self) {
            unsafe { libc::freeifaddrs(self.0) };
        }
    }
    let _guard = IfaddrsGuard(ifap);

    let mut cur = ifap;
    while !cur.is_null() {
        let ifa = unsafe { &*cur };
        cur = ifa.ifa_next;
        if ifa.ifa_addr.is_null() || ifa.ifa_name.is_null() {
            continue;
        }
        let matched = unsafe {
            let family = (*ifa.ifa_addr).sa_family as libc::c_int;
            if family == libc::AF_INET {
                let sin = &*(ifa.ifa_addr as *const libc::sockaddr_in);
                let ip = std::net::IpAddr::V4(std::net::Ipv4Addr::from(
                    sin.sin_addr.s_addr.to_ne_bytes(),
                ));
                ip == target
            } else if family == libc::AF_INET6 {
                let sin6 = &*(ifa.ifa_addr as *const libc::sockaddr_in6);
                let ip = normalize_ip(std::net::IpAddr::V6(std::net::Ipv6Addr::from(
                    sin6.sin6_addr.s6_addr,
                )));
                ip == target
            } else {
                false
            }
        };
        if matched {
            let c_name = unsafe { std::ffi::CStr::from_ptr(ifa.ifa_name) };
            if let Ok(name) = c_name.to_str() {
                return Some(name.to_string());
            }
        }
    }
    None
}

fn is_usb_local_ip(local_ip: std::net::IpAddr) -> bool {
    #[cfg(unix)]
    {
        if let Some(iface) = lookup_interface_name_for_local_ip(local_ip) {
            if is_usb_interface_name(&iface) {
                return true;
            }
            #[cfg(target_os = "linux")]
            {
                if std::path::Path::new(&format!("/sys/class/net/{}/wireless", iface)).exists()
                    || std::path::Path::new(&format!("/sys/class/net/{}/phy80211", iface)).exists()
                {
                    return false;
                }
                if let Ok(target) =
                    std::fs::read_link(format!("/sys/class/net/{}/device/driver", iface))
                {
                    if is_usb_sysfs_driver(&target.to_string_lossy()) {
                        return true;
                    }
                }
            }
        }
    }
    let _ = local_ip;
    false
}

/// Classifies whether a connected TCP transport operates over a USB tunnel or USB tethering NIC.
pub fn classify_tcp_is_usb(
    local_addr: Option<std::net::SocketAddr>,
    peer_addr: Option<std::net::SocketAddr>,
    endpoint_hint: Option<&str>,
) -> bool {
    if endpoint_hint.is_some_and(is_usb_endpoint_hint) {
        return true;
    }
    if peer_addr.is_some_and(|peer| is_usb_ip(peer.ip())) {
        return true;
    }
    local_addr.is_some_and(|local| is_usb_ip(local.ip()) || is_usb_local_ip(local.ip()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};

    #[test]
    fn test_is_usb_ip_handles_loopback_v4_mapped_and_tether_ranges() {
        assert!(is_usb_ip(IpAddr::V4(Ipv4Addr::LOCALHOST)));
        assert!(is_usb_ip(IpAddr::V6(Ipv6Addr::LOCALHOST)));
        assert!(is_usb_ip(IpAddr::V6(
            Ipv4Addr::new(127, 0, 0, 1).to_ipv6_mapped()
        )));
        assert!(is_usb_ip(IpAddr::V4(Ipv4Addr::new(10, 125, 0, 1))));
        assert!(is_usb_ip(IpAddr::V4(Ipv4Addr::new(10, 104, 12, 34))));
        assert!(is_usb_ip(IpAddr::V4(Ipv4Addr::new(192, 168, 42, 129))));
        assert!(!is_usb_ip(IpAddr::V4(Ipv4Addr::new(10, 128, 127, 60))));
        assert!(!is_usb_ip(IpAddr::V4(Ipv4Addr::new(192, 168, 1, 13))));
    }

    #[test]
    fn test_is_usb_endpoint_hint_and_loopback() {
        assert!(is_loopback_endpoint("127.0.0.1:9876"));
        assert!(is_loopback_endpoint("localhost:9876"));
        assert!(is_loopback_endpoint("[::1]:9876"));
        assert!(is_loopback_endpoint("[::ffff:127.0.0.1]:9876"));
        assert!(!is_loopback_endpoint("10.128.127.60:9876"));

        assert!(is_usb_endpoint_hint("127.0.0.1:9876"));
        assert!(is_usb_endpoint_hint("[::1]:9876"));
        assert!(is_usb_endpoint_hint("10.248.133.137:9876#usb"));
        assert!(is_usb_endpoint_hint("10.248.133.137:9876?transport=usb"));
        assert!(is_usb_endpoint_hint("192.168.42.129:9876"));
        assert!(!is_usb_endpoint_hint("10.128.127.60:9876"));
        assert!(!is_usb_endpoint_hint("usb-nas.local:9876"));
        assert!(!is_usb_endpoint_hint("192.168.1.50:9876"));
    }

    #[test]
    fn test_usb_interface_wifi_name_and_sysfs_driver_classification() {
        assert!(is_usb_interface_name("rndis0"));
        assert!(is_usb_interface_name("usb0"));
        assert!(is_usb_interface_name("ncm0"));
        assert!(!is_usb_interface_name("wlp4s0"));
        assert!(!is_usb_interface_name("enp5s0f3u2"));

        assert!(is_wifi_interface_name("wlan0"));
        assert!(is_wifi_interface_name("wlan2"));
        assert!(is_wifi_interface_name("p2p-wlan0-0"));
        assert!(is_wifi_interface_name("ap0"));
        assert!(is_wifi_interface_name("swlan0"));
        assert!(!is_wifi_interface_name("rndis0"));
        assert!(!is_wifi_interface_name("enp5s0f3u2"));

        assert!(is_usb_sysfs_driver("../../../../bus/usb/drivers/rndis_host"));
        assert!(is_usb_sysfs_driver("../../../../bus/usb/drivers/cdc_ncm"));
        assert!(!is_usb_sysfs_driver("../../../../bus/usb/drivers/mt76x2u"));
        assert!(!is_usb_sysfs_driver("../../../../bus/usb/drivers/r8152"));
        assert!(!is_usb_sysfs_driver("../../../../bus/usb"));
        assert!(!is_usb_sysfs_driver("../../../../bus/pci/drivers/ath10k_pci"));
    }

    #[test]
    fn test_classify_tcp_is_usb() {
        let usb_peer: SocketAddr = "127.0.0.1:9876".parse().unwrap();
        let wifi_peer: SocketAddr = "10.128.127.130:54321".parse().unwrap();
        let mapped_usb_peer: SocketAddr = "[::ffff:127.0.0.1]:9876".parse().unwrap();

        assert!(classify_tcp_is_usb(None, Some(usb_peer), None));
        assert!(classify_tcp_is_usb(None, Some(mapped_usb_peer), None));
        assert!(classify_tcp_is_usb(
            None,
            Some(wifi_peer),
            Some("10.248.133.137:9876#usb")
        ));
        assert!(!classify_tcp_is_usb(None, Some(wifi_peer), None));
    }
}
