use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use turbotransfer_core::transfer::api::get_local_device_name;
use turbotransfer_core::transfer::{default_data_dir, TransportPreference};

pub const TRANSPORT_PREF_OPTIONS: [&str; 4] = [
    "Automatic",
    "Combined",
    "USB only",
    "Wi-Fi Direct only",
];

pub const P2P_BAND_OPTIONS: [&str; 2] = ["5 GHz (Primary)", "2.4 GHz (Fallback)"];

pub const POLL_INTERVAL_OPTIONS: [u64; 3] = [150, 250, 500];

fn default_device_name() -> String {
    get_local_device_name()
}

fn default_transport_pref() -> String {
    "Automatic".to_string()
}

fn default_download_dir() -> String {
    if let Some(home) = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")) {
        PathBuf::from(home)
            .join("Downloads")
            .to_string_lossy()
            .to_string()
    } else {
        "./downloads".to_string()
    }
}

fn default_p2p_band() -> String {
    "5 GHz (Primary)".to_string()
}

fn default_poll_interval_ms() -> u64 {
    250
}

/// Persisted configuration settings for TurboTransfer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TurboSettings {
    /// Human-readable local device name advertised in `HelloData`.
    #[serde(default = "default_device_name")]
    pub device_name: String,
    /// Default transport preference ("Automatic", "Combined", "USB only", "Wi-Fi Direct only").
    #[serde(default = "default_transport_pref")]
    pub transport_pref: String,
    /// Download directory for incoming files.
    #[serde(default = "default_download_dir")]
    pub download_dir: String,
    /// Wi-Fi Direct frequency band ("5 GHz (Primary)", "2.4 GHz (Fallback)").
    #[serde(default = "default_p2p_band")]
    pub p2p_band: String,
    /// Live UI progress polling interval in milliseconds (150, 250, or 500ms).
    #[serde(default = "default_poll_interval_ms")]
    pub poll_interval_ms: u64,
}

impl Default for TurboSettings {
    fn default() -> Self {
        Self {
            device_name: default_device_name(),
            transport_pref: default_transport_pref(),
            download_dir: default_download_dir(),
            p2p_band: default_p2p_band(),
            poll_interval_ms: default_poll_interval_ms(),
        }
    }
}

impl TurboSettings {
    /// Returns the standard path to `settings.json`.
    pub fn config_path() -> PathBuf {
        default_data_dir().join("settings.json")
    }

    /// Loads settings from disk or returns default configuration if not found.
    pub fn load_or_default() -> Self {
        let path = Self::config_path();
        Self::load_from_path(&path).unwrap_or_default()
    }

    /// Loads settings from a specific file path, normalizing empty defaults.
    pub fn load_from_path(path: &Path) -> Option<Self> {
        let content = std::fs::read_to_string(path).ok()?;
        let mut settings: Self = serde_json::from_str(&content).ok()?;
        if settings.device_name.trim().is_empty() {
            settings.device_name = default_device_name();
        }
        if !POLL_INTERVAL_OPTIONS.contains(&settings.poll_interval_ms) {
            settings.poll_interval_ms = 250;
        }
        Some(settings)
    }

    /// Saves settings to disk at standard `settings.json` location.
    pub fn save(&self) -> Result<(), std::io::Error> {
        let path = Self::config_path();
        self.save_to_path(&path)
    }

    /// Saves settings to a specific file path.
    pub fn save_to_path(&self, path: &Path) -> Result<(), std::io::Error> {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;
        std::fs::write(path, json)
    }

    /// Resolves the expanded download directory `PathBuf`.
    pub fn resolved_download_dir(&self) -> PathBuf {
        expand_tilde(&self.download_dir)
    }

    /// Maps configured transport label to core `TransportPreference`.
    pub fn preferred_transport(&self) -> TransportPreference {
        transport_pref_from_str(&self.transport_pref)
    }
}

/// Converts a transport label to `TransportPreference`.
pub fn transport_pref_from_str(label: &str) -> TransportPreference {
    match label.trim().to_ascii_lowercase().as_str() {
        "combined" => TransportPreference::Combined,
        "usb only" | "usb" => TransportPreference::UsbOnly,
        "wi-fi direct only" | "wifi direct only" | "wi-fi only" | "5 ghz only" => {
            TransportPreference::WifiDirectOnly
        }
        _ => TransportPreference::Automatic,
    }
}

/// Converts `TransportPreference` to display label.
pub fn transport_pref_to_str(pref: TransportPreference) -> &'static str {
    match pref {
        TransportPreference::Automatic => "Automatic",
        TransportPreference::Combined => "Combined",
        TransportPreference::UsbOnly => "USB only",
        TransportPreference::WifiDirectOnly => "Wi-Fi Direct only",
    }
}

/// Expands leading `~` or `~/` against `$HOME` / `$USERPROFILE`.
pub fn expand_tilde(raw: &str) -> PathBuf {
    let trimmed = raw.trim();
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"));
    if trimmed == "~" {
        if let Some(h) = home {
            return PathBuf::from(h);
        }
    } else if let Some(rest) = trimmed.strip_prefix("~/").or_else(|| trimmed.strip_prefix("~\\")) {
        if let Some(h) = home {
            return PathBuf::from(h).join(rest);
        }
    }
    PathBuf::from(trimmed)
}

/// Expands `~` and ensures the target path is a valid, writable directory (creating it if missing).
pub fn validate_download_dir(raw: &str) -> Result<PathBuf, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("Download folder cannot be empty".to_string());
    }
    let expanded = expand_tilde(trimmed);
    if expanded.exists() {
        if !expanded.is_dir() {
            return Err(format!(
                "'{}' exists and is not a directory",
                expanded.display()
            ));
        }
    } else {
        std::fs::create_dir_all(&expanded).map_err(|e| {
            format!("Cannot create folder '{}': {}", expanded.display(), e)
        })?;
    }
    Ok(expanded)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_settings_json_roundtrip() {
        let temp_dir = tempfile::tempdir().unwrap();
        let path = temp_dir.path().join("settings.json");

        let mut settings = TurboSettings::default();
        settings.device_name = "Workstation-Alpha".to_string();
        settings.transport_pref = "Combined".to_string();
        settings.download_dir = temp_dir.path().to_string_lossy().to_string();
        settings.p2p_band = "2.4 GHz (Fallback)".to_string();
        settings.poll_interval_ms = 150;

        settings.save_to_path(&path).unwrap();
        let loaded = TurboSettings::load_from_path(&path).unwrap();

        assert_eq!(settings, loaded);
        assert_eq!(loaded.device_name, "Workstation-Alpha");
        assert_eq!(loaded.transport_pref, "Combined");
        assert_eq!(loaded.p2p_band, "2.4 GHz (Fallback)");
        assert_eq!(loaded.poll_interval_ms, 150);
    }

    #[test]
    fn test_legacy_settings_deserialize_defaults_new_fields() {
        let temp_dir = tempfile::tempdir().unwrap();
        let path = temp_dir.path().join("legacy.json");
        std::fs::write(
            &path,
            r#"{
                "transport_pref": "USB only",
                "download_dir": "/tmp/recv",
                "p2p_band": "5 GHz (Primary)",
                "poll_interval_ms": 500
            }"#,
        )
        .unwrap();

        let loaded = TurboSettings::load_from_path(&path).unwrap();
        assert!(!loaded.device_name.trim().is_empty());
        assert_eq!(loaded.transport_pref, "USB only");
        assert_eq!(loaded.download_dir, "/tmp/recv");
        assert_eq!(loaded.poll_interval_ms, 500);
    }

    #[test]
    fn test_expand_tilde_and_validate_download_dir() {
        let home = std::env::var_os("HOME")
            .or_else(|| std::env::var_os("USERPROFILE"))
            .map(PathBuf::from);
        if let Some(h) = home {
            assert_eq!(expand_tilde("~"), h);
            assert_eq!(expand_tilde("~/Downloads"), h.join("Downloads"));
        }

        let temp_dir = tempfile::tempdir().unwrap();
        let sub = temp_dir.path().join("incoming_files");
        let validated = validate_download_dir(sub.to_str().unwrap()).unwrap();
        assert!(validated.is_dir());

        let file_path = temp_dir.path().join("not_a_dir.txt");
        std::fs::write(&file_path, b"x").unwrap();
        assert!(validate_download_dir(file_path.to_str().unwrap()).is_err());
        assert!(validate_download_dir("   ").is_err());
    }
}
