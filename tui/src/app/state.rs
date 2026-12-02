use std::path::{Path, PathBuf};
use tokio::sync::mpsc::UnboundedReceiver;
use turbotransfer_core::benchmark::{
    BenchmarkResult, CalibrationProgressUpdate, CalibrationResult, SavedCalibrationConfig,
};
use turbotransfer_core::manifest::TransferStatus;
use turbotransfer_core::transfer::api::set_local_device_name;
use turbotransfer_core::transfer::{
    DeviceInfo, TransferProgress, TransferSummary, TransportPreference,
};
use turbotransfer_core::util::telemetry::BottleneckReport;
use uuid::Uuid;

use crate::config::TurboSettings;

pub const TRANSPORT_MODES: [(&str, &str, TransportPreference); 4] = [
    (
        "Automatic",
        "Dynamic scheduler balancing all available links",
        TransportPreference::Automatic,
    ),
    (
        "Combined",
        "Aggregates USB ADB tunnel and 5 GHz Wi-Fi Direct",
        TransportPreference::Combined,
    ),
    (
        "USB Only",
        "Direct zero-config wired transfer over USB cable",
        TransportPreference::UsbOnly,
    ),
    (
        "Wi-Fi Direct Only",
        "Pure wireless transfer between phone and PC",
        TransportPreference::WifiDirectOnly,
    ),
];

pub const BENCHMARK_SIZES: [u32; 4] = [100, 250, 500, 1000];

/// Top-level workspace identifiers (4 tabs + Hub-launched FileBrowser).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Hub,
    Activity,
    Tune,
    Settings,
    FileBrowser,
}

impl Screen {
    pub const TOP_TABS: [(Screen, &str, &str); 4] = [
        (Screen::Hub, "1", "Hub"),
        (Screen::Activity, "2", "Activity"),
        (Screen::Tune, "3", "Tune"),
        (Screen::Settings, "4", "Settings"),
    ];
}

/// Activity workspace sub-filters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActivityTab {
    All,
    Resumable,
    Completed,
}

impl ActivityTab {
    pub const ALL: [ActivityTab; 3] = [
        ActivityTab::All,
        ActivityTab::Resumable,
        ActivityTab::Completed,
    ];

    pub fn title(&self) -> &'static str {
        match self {
            ActivityTab::All => "All",
            ActivityTab::Resumable => "Resumable",
            ActivityTab::Completed => "Completed",
        }
    }

    pub fn next(&self) -> Self {
        match self {
            ActivityTab::All => ActivityTab::Resumable,
            ActivityTab::Resumable => ActivityTab::Completed,
            ActivityTab::Completed => ActivityTab::All,
        }
    }

    pub fn prev(&self) -> Self {
        match self {
            ActivityTab::All => ActivityTab::Completed,
            ActivityTab::Resumable => ActivityTab::All,
            ActivityTab::Completed => ActivityTab::Resumable,
        }
    }
}

/// Inline Hub overlays.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HubOverlay {
    None,
    PeerSelector,
    TransportSelector,
}

/// Editable/cyclable fields on the Settings tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsField {
    DeviceName,
    DownloadDir,
    TransportPref,
    P2pBand,
    PollInterval,
}

impl SettingsField {
    pub const ALL: [SettingsField; 5] = [
        SettingsField::DeviceName,
        SettingsField::DownloadDir,
        SettingsField::TransportPref,
        SettingsField::P2pBand,
        SettingsField::PollInterval,
    ];
}

/// Active inline text input target.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputTarget {
    None,
    SettingsDeviceName,
    SettingsDownloadDir,
    TunePeerAddress,
}

/// Completion verdict summary displayed on Hub after a transfer finishes.
#[derive(Debug, Clone)]
pub struct CompletedVerdict {
    pub transfer_id: Uuid,
    pub file_name: String,
    pub total_bytes: u64,
    pub file_count: usize,
    pub duration_secs: f64,
    pub avg_mbps: f64,
    pub peak_mbps: f64,
    pub usb_mbps: f64,
    pub wifi_mbps: f64,
    pub usb_bytes: u64,
    pub wifi_bytes: u64,
    pub peer_name: String,
    pub is_outgoing: bool,
    pub report: Option<BottleneckReport>,
}

/// Inline Breakdown & Engine Logs Drawer state in Activity.
#[derive(Debug, Clone)]
pub struct ActivityInspector {
    pub summary: TransferSummary,
    pub report: Option<BottleneckReport>,
    pub log_lines: Vec<String>,
    pub log_scroll: usize,
    pub show_logs: bool,
    pub loading: bool,
}

/// Background peer/hotspot discovery snapshot.
#[derive(Debug, Clone)]
pub struct DiscoverySnapshot {
    pub devices: Vec<DeviceInfo>,
    pub resolved_peer_name: Option<String>,
    pub hotspot_available: bool,
    pub hotspot_connected: bool,
    pub hotspot_ssid: Option<String>,
    pub usb_connected: bool,
}

/// TUI application state.
pub struct AppState {
    pub current_screen: Screen,
    pub settings: TurboSettings,
    pub settings_path_override: Option<PathBuf>,
    pub settings_index: usize,
    pub input_target: InputTarget,
    pub edit_buffer: String,
    pub status_message: Option<String>,
    pub running: bool,

    // Send queue & active transfer state
    pub selected_file_path: Option<PathBuf>,
    pub send_queue: Vec<PathBuf>,
    pub queue_selected_index: usize,
    pub current_queue_index: usize,
    pub target_device_id: Option<Uuid>,
    pub target_transport_pref: Option<TransportPreference>,
    pub selected_device_index: usize,
    pub selected_transport_index: usize,
    pub hub_overlay: HubOverlay,
    pub hub_show_send_while_armed: bool,
    pub show_engine_details: bool,
    pub show_verdict_breakdown: bool,
    pub completed_verdict: Option<CompletedVerdict>,
    pub is_starting_transfer: bool,
    pub active_transfer_id: Option<Uuid>,
    pub active_progress: Option<TransferProgress>,
    pub active_peak_mbps: f64,
    pub active_is_outgoing: bool,
    pub batch_total_bytes: u64,
    pub batch_usb_bytes: u64,
    pub batch_wifi_bytes: u64,
    pub batch_duration_secs: f64,
    pub seen_completed_ids: std::collections::HashSet<Uuid>,

    // Persistent Receive lifecycle state
    pub receive_armed: bool,
    pub receive_yielded_for_tx: bool,
    pub receive_error: Option<String>,

    // File Browser state
    pub browser_current_dir: PathBuf,
    pub browser_entries: Vec<PathBuf>,
    pub browser_selected_index: usize,
    pub file_search_query: String,
    pub last_search_keystroke: Option<std::time::Instant>,

    // Discovery & Hotspot state
    pub cached_devices: Vec<DeviceInfo>,
    pub resolved_peer_name: Option<String>,
    pub hotspot_available: bool,
    pub hotspot_connected: bool,
    pub hotspot_ssid: Option<String>,
    pub is_connecting_hotspot: bool,
    pub usb_connected: bool,
    pub is_discovering: bool,
    pub last_discovery_at: Option<std::time::Instant>,
    pub saved_calibration: Option<SavedCalibrationConfig>,

    // Activity state
    pub activity_tab: ActivityTab,
    pub cached_transfers: Vec<TransferSummary>,
    pub selected_transfer_index: usize,
    pub activity_inspector: Option<ActivityInspector>,
    pub last_activity_refresh_at: Option<std::time::Instant>,

    // Tune (Calibration & Benchmark) state
    pub benchmark_size_mb: u32,
    pub benchmark_result: Option<BenchmarkResult>,
    pub is_benchmarking: bool,
    pub is_calibrating: bool,
    pub calibration_progress: Option<CalibrationProgressUpdate>,
    pub calibration_result: Option<CalibrationResult>,
    pub peer_address_input: String,

    // Non-blocking async channels
    pub discovery_rx: Option<UnboundedReceiver<DiscoverySnapshot>>,
    pub hotspot_rx: Option<UnboundedReceiver<Result<String, String>>>,
    pub tx_start_rx: Option<UnboundedReceiver<Result<Uuid, String>>>,
    pub receive_rx: Option<UnboundedReceiver<Result<String, String>>>,
    pub transfers_rx: Option<UnboundedReceiver<Vec<TransferSummary>>>,
    pub inspector_rx: Option<UnboundedReceiver<(Uuid, Option<BottleneckReport>, Vec<String>)>>,
    pub verdict_report_rx: Option<UnboundedReceiver<(Uuid, Option<BottleneckReport>)>>,
    pub benchmark_rx: Option<UnboundedReceiver<Result<BenchmarkResult, String>>>,
    pub calibration_rx: Option<UnboundedReceiver<Result<CalibrationResult, String>>>,
    pub calibration_prog_rx: Option<UnboundedReceiver<CalibrationProgressUpdate>>,
}

impl Default for AppState {
    fn default() -> Self {
        Self::new()
    }
}

impl AppState {
    pub fn new() -> Self {
        let initial_dir = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
        let settings = TurboSettings::load_or_default();
        set_local_device_name(settings.device_name.clone());

        let selected_transport_index = match settings.preferred_transport() {
            TransportPreference::Automatic => 0,
            TransportPreference::Combined => 1,
            TransportPreference::UsbOnly => 2,
            TransportPreference::WifiDirectOnly => 3,
        };

        let mut app = Self {
            current_screen: Screen::Hub,
            settings,
            settings_path_override: None,
            settings_index: 0,
            input_target: InputTarget::None,
            edit_buffer: String::new(),
            status_message: None,
            running: true,

            selected_file_path: None,
            send_queue: Vec::new(),
            queue_selected_index: 0,
            current_queue_index: 0,
            target_device_id: None,
            target_transport_pref: None,
            selected_device_index: 0,
            selected_transport_index,
            hub_overlay: HubOverlay::None,
            hub_show_send_while_armed: false,
            show_engine_details: false,
            show_verdict_breakdown: false,
            completed_verdict: None,
            is_starting_transfer: false,
            active_transfer_id: None,
            active_progress: None,
            active_peak_mbps: 0.0,
            active_is_outgoing: true,
            batch_total_bytes: 0,
            batch_usb_bytes: 0,
            batch_wifi_bytes: 0,
            batch_duration_secs: 0.0,
            seen_completed_ids: std::collections::HashSet::new(),

            receive_armed: false,
            receive_yielded_for_tx: false,
            receive_error: None,

            browser_current_dir: initial_dir,
            browser_entries: Vec::new(),
            browser_selected_index: 0,
            file_search_query: String::new(),
            last_search_keystroke: None,

            cached_devices: Vec::new(),
            resolved_peer_name: None,
            hotspot_available: false,
            hotspot_connected: false,
            hotspot_ssid: None,
            is_connecting_hotspot: false,
            usb_connected: false,
            is_discovering: false,
            last_discovery_at: None,
            saved_calibration: None,

            activity_tab: ActivityTab::All,
            cached_transfers: Vec::new(),
            selected_transfer_index: 0,
            activity_inspector: None,
            last_activity_refresh_at: None,

            benchmark_size_mb: 250,
            benchmark_result: None,
            is_benchmarking: false,
            is_calibrating: false,
            calibration_progress: None,
            calibration_result: None,
            peer_address_input: String::new(),

            discovery_rx: None,
            hotspot_rx: None,
            tx_start_rx: None,
            receive_rx: None,
            transfers_rx: None,
            inspector_rx: None,
            verdict_report_rx: None,
            benchmark_rx: None,
            calibration_rx: None,
            calibration_prog_rx: None,
        };

        app.refresh_browser_entries();
        app.refresh_saved_calibration();
        app.refresh_devices_async();
        app
    }

    pub fn is_editing(&self) -> bool {
        self.input_target != InputTarget::None
    }

    pub fn selected_transport_pref(&self) -> TransportPreference {
        TRANSPORT_MODES
            .get(self.selected_transport_index)
            .map(|(_, _, p)| *p)
            .unwrap_or(TransportPreference::Automatic)
    }

    pub fn selected_transport_label(&self) -> &'static str {
        TRANSPORT_MODES
            .get(self.selected_transport_index)
            .map(|(name, _, _)| *name)
            .unwrap_or("Automatic")
    }

    pub fn selected_device(&self) -> Option<&DeviceInfo> {
        self.cached_devices.get(self.selected_device_index)
    }

    pub fn has_peer(&self) -> bool {
        !self.cached_devices.is_empty() || self.resolved_peer_name.is_some()
    }

    /// Resolves the cleanest human-readable name for the active/selected peer.
    pub fn active_peer_name(&self) -> String {
        if let Some(ref resolved) = self.resolved_peer_name {
            let trimmed = resolved.trim();
            if !trimmed.is_empty() {
                return trimmed.to_string();
            }
        }
        if let Some(dev) = self.selected_device() {
            return clean_device_display_name(&dev.device_name);
        }
        if !self.peer_address_input.trim().is_empty() {
            return self.peer_address_input.trim().to_string();
        }
        "Peer".to_string()
    }

    /// Active transport summary string for the selected peer.
    pub fn active_peer_transport_summary(&self) -> String {
        if let Some(dev) = self.selected_device() {
            if self.hotspot_connected || dev.transport.contains("5 GHz") || dev.transport.contains("Wi-Fi") {
                if self.usb_connected || dev.transport.contains("USB") {
                    return "USB + 5 GHz".to_string();
                }
                return "5 GHz".to_string();
            }
            if dev.transport.contains("USB") {
                return "USB".to_string();
            }
            return dev.transport.clone();
        }
        self.selected_transport_label().to_string()
    }

    /// Returns candidate lookup keys for saved link calibration matching `core`.
    pub fn calibration_lookup_keys(&self) -> Vec<String> {
        let mut keys = Vec::new();
        if let Some(dev) = self.selected_device() {
            keys.push(dev.device_id.to_string());
        }
        let addr = self.peer_address_input.trim();
        if !addr.is_empty() {
            keys.push(addr.to_string());
        }
        if let Some(ref peer) = self.resolved_peer_name {
            let t = peer.trim();
            if !t.is_empty() {
                keys.push(t.to_string());
            }
        }
        keys.push(String::new());
        keys
    }

    /// Returns the filtered and deterministically sorted transfers for the Activity tab.
    pub fn filtered_activity_transfers(&self) -> Vec<&TransferSummary> {
        self.cached_transfers
            .iter()
            .filter(|t| match self.activity_tab {
                ActivityTab::All => true,
                ActivityTab::Resumable => {
                    t.status == TransferStatus::Paused || t.status == TransferStatus::Failed
                }
                ActivityTab::Completed => t.status == TransferStatus::Completed,
            })
            .collect()
    }

    /// Clamps `selected_transfer_index` to the bounds of the current filtered Activity list.
    pub fn clamp_activity_selection(&mut self) {
        let len = self.filtered_activity_transfers().len();
        if len == 0 {
            self.selected_transfer_index = 0;
        } else if self.selected_transfer_index >= len {
            self.selected_transfer_index = len - 1;
        }
    }

    /// Clamps `queue_selected_index` to valid bounds.
    pub fn clamp_queue_selection(&mut self) {
        if self.send_queue.is_empty() {
            self.queue_selected_index = 0;
        } else if self.queue_selected_index >= self.send_queue.len() {
            self.queue_selected_index = self.send_queue.len() - 1;
        }
    }

    /// Appends unique valid file paths (recursively expanding directories) to `send_queue`.
    pub fn enqueue_paths(&mut self, paths: &[PathBuf]) -> usize {
        let mut added = 0usize;
        for path in paths {
            if path.is_dir() {
                let mut files = Vec::new();
                collect_files_recursive(path, &mut files);
                files.sort();
                for f in files {
                    if !self.send_queue.contains(&f) {
                        self.send_queue.push(f);
                        added += 1;
                    }
                }
            } else if path.is_file() && !self.send_queue.contains(path) {
                self.send_queue.push(path.clone());
                added += 1;
            }
        }
        if self.selected_file_path.is_none() {
            self.selected_file_path = self.send_queue.first().cloned();
        }
        self.clamp_queue_selection();
        added
    }

    /// Refreshes entries in the file browser directory.
    pub fn refresh_browser_entries(&mut self) {
        if let Ok(canonical) = std::fs::canonicalize(&self.browser_current_dir) {
            let path_str = canonical.to_string_lossy();
            if let Some(stripped) = path_str.strip_prefix(r"\\?\") {
                self.browser_current_dir = PathBuf::from(stripped);
            } else {
                self.browser_current_dir = canonical;
            }
        }

        let mut entries = Vec::new();
        if let Ok(dir_entries) = std::fs::read_dir(&self.browser_current_dir) {
            for entry in dir_entries.flatten() {
                entries.push(entry.path());
            }
        }
        entries.sort_by(|a, b| {
            let a_is_dir = a.is_dir();
            let b_is_dir = b.is_dir();
            if a_is_dir && !b_is_dir {
                std::cmp::Ordering::Less
            } else if !a_is_dir && b_is_dir {
                std::cmp::Ordering::Greater
            } else {
                a.file_name().cmp(&b.file_name())
            }
        });

        self.browser_entries = entries;
        self.browser_selected_index = 0;
        self.file_search_query.clear();
        self.last_search_keystroke = None;
    }

    /// Handles incremental type-ahead navigation in the file browser.
    pub fn handle_browser_type_ahead(&mut self, c: char) {
        if let Some(last_time) = self.last_search_keystroke {
            if last_time.elapsed().as_secs() >= 2 {
                self.file_search_query.clear();
            }
        }
        self.file_search_query.push(c);
        self.last_search_keystroke = Some(std::time::Instant::now());

        let query = self.file_search_query.to_lowercase();

        if let Some(pos) = self.browser_entries.iter().position(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .map(|name| name.to_lowercase().starts_with(&query))
                .unwrap_or(false)
        }) {
            self.browser_selected_index = pos + 1;
            return;
        }

        if let Some(pos) = self.browser_entries.iter().position(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .map(|name| name.to_lowercase().contains(&query))
                .unwrap_or(false)
        }) {
            self.browser_selected_index = pos + 1;
        }
    }

    /// Handles backspace in file browser type-ahead search.
    pub fn handle_browser_backspace(&mut self) -> bool {
        if !self.file_search_query.is_empty() {
            self.file_search_query.pop();
            self.last_search_keystroke = Some(std::time::Instant::now());
            if !self.file_search_query.is_empty() {
                let query = self.file_search_query.to_lowercase();
                if let Some(pos) = self.browser_entries.iter().position(|p| {
                    p.file_name()
                        .and_then(|n| n.to_str())
                        .map(|name| {
                            name.to_lowercase().starts_with(&query)
                                || name.to_lowercase().contains(&query)
                        })
                        .unwrap_or(false)
                }) {
                    self.browser_selected_index = pos + 1;
                }
            }
            true
        } else {
            false
        }
    }

    /// Clears file browser type-ahead search buffer.
    pub fn clear_browser_search(&mut self) {
        self.file_search_query.clear();
        self.last_search_keystroke = None;
    }

    /// Toggles file or folder selection in the send queue.
    pub fn toggle_browser_selection(&mut self) {
        if self.browser_selected_index == 0 {
            let mut files = Vec::new();
            collect_files_recursive(&self.browser_current_dir, &mut files);
            if files.is_empty() {
                self.status_message = Some("Folder contains no files".to_string());
                return;
            }
            let all_present = files.iter().all(|f| self.send_queue.contains(f));
            if all_present {
                self.send_queue.retain(|f| !files.contains(f));
                self.status_message = Some(format!(
                    "Removed folder ({} files) from queue",
                    files.len()
                ));
            } else {
                for f in &files {
                    if !self.send_queue.contains(f) {
                        self.send_queue.push(f.clone());
                    }
                }
                self.status_message =
                    Some(format!("Added folder ({} files) to queue", files.len()));
            }
        } else {
            let entry_idx = self.browser_selected_index - 1;
            if let Some(path) = self.browser_entries.get(entry_idx).cloned() {
                if path.is_dir() {
                    let mut files = Vec::new();
                    collect_files_recursive(&path, &mut files);
                    if files.is_empty() {
                        self.status_message = Some("Folder contains no files".to_string());
                        return;
                    }
                    let all_present = files.iter().all(|f| self.send_queue.contains(f));
                    let name = path.file_name().unwrap_or_default().to_string_lossy();
                    if all_present {
                        self.send_queue.retain(|f| !files.contains(f));
                        self.status_message = Some(format!(
                            "Removed '{}' ({} files) from queue",
                            name,
                            files.len()
                        ));
                    } else {
                        for f in &files {
                            if !self.send_queue.contains(f) {
                                self.send_queue.push(f.clone());
                            }
                        }
                        self.status_message = Some(format!(
                            "Added '{}' ({} files) to queue",
                            name,
                            files.len()
                        ));
                    }
                } else if let Some(pos) = self.send_queue.iter().position(|p| p == &path) {
                    self.send_queue.remove(pos);
                    let name = path.file_name().unwrap_or_default().to_string_lossy();
                    self.status_message = Some(format!("Removed '{}' from queue", name));
                } else {
                    self.send_queue.push(path.clone());
                    let name = path.file_name().unwrap_or_default().to_string_lossy();
                    self.status_message = Some(format!("Added '{}' to queue", name));
                }
            }
        }
        self.selected_file_path = self.send_queue.first().cloned();
        self.clamp_queue_selection();
    }

    /// Returns total bytes in the send queue.
    pub fn queue_total_bytes(&self) -> u64 {
        self.send_queue
            .iter()
            .map(|p| std::fs::metadata(p).map(|m| m.len()).unwrap_or(0))
            .sum()
    }
}

/// Cleans verbose core device labels (e.g. `"Android Phone: CPH2653 (serial)"` -> `"CPH2653"`).
pub fn clean_device_display_name(raw: &str) -> String {
    let trimmed = raw.trim();
    if let Some(rest) = trimmed
        .strip_prefix("Android Phone: ")
        .or_else(|| trimmed.strip_prefix("Android Device: "))
    {
        if let Some((model, _serial)) = rest.rsplit_once(" (") {
            let m = model.trim();
            if !m.is_empty() {
                return m.to_string();
            }
        }
        return rest.to_string();
    }
    trimmed.to_string()
}

/// Recursively traverses a directory and collects all readable file paths.
pub fn collect_files_recursive(dir: &Path, result: &mut Vec<PathBuf>) {
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                collect_files_recursive(&path, result);
            } else if path.is_file() {
                result.push(path);
            }
        }
    }
}
