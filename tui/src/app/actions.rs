use std::sync::LazyLock;
use std::time::Duration;
use uuid::Uuid;

static RECEIVE_OP_LOCK: LazyLock<tokio::sync::Mutex<()>> =
    LazyLock::new(|| tokio::sync::Mutex::new(()));

async fn yield_receive_listener_for_tx(should_yield: bool) {
    if should_yield {
        let _ = tokio::task::spawn_blocking(|| {
            leave_receive_mode(None);
        })
        .await;
        // Let the aborted Tokio accept task run its destructor and close 0.0.0.0:9876
        tokio::task::yield_now().await;
        tokio::time::sleep(Duration::from_millis(35)).await;
    }
}

use turbotransfer_core::benchmark::{
    cancel_calibration, clear_saved_calibration, get_saved_calibration, run_calibration,
    CalibrationProgressCallback, CalibrationProgressUpdate,
};
use turbotransfer_core::manifest::{TransferRole, TransferStatus};
use turbotransfer_core::transfer::api::{
    probe_peer_hello, run_benchmark_with_address, set_local_device_name,
};
use turbotransfer_core::transfer::{
    cancel_transfer, enter_receive_mode, get_active_transfers, get_progress,
    get_transfer_error, get_transfers, leave_receive_mode, pause_transfer, resume_transfer,
    start_transfer, DeviceInfo, TransportPreference,
};
use turbotransfer_core::transport::{UsbTransport, WifiDirectTransport};

use crate::config::{
    transport_pref_to_str, validate_download_dir, P2P_BAND_OPTIONS, POLL_INTERVAL_OPTIONS,
    TRANSPORT_PREF_OPTIONS,
};
use crate::telemetry::{load_bottleneck_report, load_transfer_log_lines};

use super::state::{
    ActivityInspector, AppState, CompletedVerdict, DiscoverySnapshot, HubOverlay, InputTarget,
    Screen, SettingsField, TRANSPORT_MODES,
};

impl AppState {
    /// Triggers passive background peer + hotspot + `HelloData` discovery without hijacking port 9876.
    pub fn refresh_devices_async(&mut self) {
        if self.is_discovering {
            return;
        }
        let Ok(handle) = tokio::runtime::Handle::try_current() else {
            return;
        };

        self.is_discovering = true;
        self.last_discovery_at = Some(std::time::Instant::now());
        let is_receiving_now = self.receive_armed && !self.receive_yielded_for_tx;
        let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
        self.discovery_rx = Some(rx);

        handle.spawn(async move {
            let blocking_res = tokio::task::spawn_blocking(move || {
                let adb_devs = UsbTransport::list_adb_devices().unwrap_or_default();
                let mut active_adb = Vec::new();
                for d in adb_devs {
                    if d.state == "device" {
                        // Only forward control port 9875 passively; never bind 9876 or force Android into Receive Mode
                        let _ = UsbTransport::setup_adb_forward(&d.serial, 9875, 9875);
                        active_adb.push(d);
                    }
                }
                let has_adb_device = !active_adb.is_empty();

                let hotspot_cfg = WifiDirectTransport::probe_hotspot_control_channel_sync(
                    Duration::from_millis(120),
                );
                let cur_ssid = WifiDirectTransport::get_current_wifi_ssid();
                let hotspot_available = has_adb_device || hotspot_cfg.is_some();
                let hotspot_ssid = hotspot_cfg.as_ref().map(|c| c.ssid.clone());
                let wifi_via_ssid = matches!(
                    (&hotspot_cfg, &cur_ssid),
                    (Some(cfg), Some(cur)) if !cfg.ssid.is_empty() && cur == &cfg.ssid
                );

                let probe_ips = turbotransfer_core::transfer::discovery::get_hotspot_probe_ips();
                let mut reachable_wifi_ip: Option<String> = None;
                for ep in &probe_ips {
                    if let Ok(sock_addr) = ep.parse::<std::net::SocketAddr>() {
                        if std::net::TcpStream::connect_timeout(
                            &sock_addr,
                            Duration::from_millis(60),
                        )
                        .is_ok()
                        {
                            reachable_wifi_ip = Some(ep.clone());
                            break;
                        }
                    }
                }

                let hotspot_connected = wifi_via_ssid || reachable_wifi_ip.is_some();
                let usb_connected = has_adb_device;

                let mut devices = Vec::new();
                for d in &active_adb {
                    let name = if let Some(ref model) = d.model {
                        format!("Android Phone: {} ({})", model, d.serial)
                    } else if let Some(ref prod) = d.product {
                        format!("Android Device: {} ({})", prod, d.serial)
                    } else {
                        format!("Android ADB Device ({})", d.serial)
                    };
                    let transport = if hotspot_connected {
                        "USB + 5 GHz Wi-Fi".to_string()
                    } else {
                        "USB (ADB Connected)".to_string()
                    };
                    devices.push(DeviceInfo {
                        device_id: Uuid::from_u128(
                            turbotransfer_core::checksum::compute_xxhash64(d.serial.as_bytes())
                                as u128,
                        ),
                        device_name: name,
                        transport,
                        is_connected: true,
                    });
                }

                if devices.is_empty() {
                    if let Some(ref ep) = reachable_wifi_ip {
                        let ip_only = ep.split(':').next().unwrap_or(ep);
                        devices.push(DeviceInfo {
                            device_id: Uuid::from_u128(
                                turbotransfer_core::checksum::compute_xxhash64(ip_only.as_bytes())
                                    as u128,
                            ),
                            device_name: format!("Android Phone ({})", ip_only),
                            transport: "5 GHz Wi-Fi Direct".to_string(),
                            is_connected: true,
                        });
                    }
                }

                let local_9876_open = !is_receiving_now
                    && std::net::TcpStream::connect_timeout(
                        &std::net::SocketAddr::from(([127, 0, 0, 1], 9876)),
                        Duration::from_millis(50),
                    )
                    .is_ok();

                (
                    devices,
                    hotspot_available,
                    hotspot_connected,
                    hotspot_ssid,
                    usb_connected,
                    reachable_wifi_ip,
                    local_9876_open,
                )
            })
            .await;

            if let Ok((
                devices,
                hotspot_available,
                hotspot_connected,
                hotspot_ssid,
                usb_connected,
                reachable_wifi_ip,
                local_9876_open,
            )) = blocking_res
            {
                let mut resolved_peer_name = None;
                if !is_receiving_now {
                    if let Some(ref ep) = reachable_wifi_ip {
                        resolved_peer_name = probe_peer_hello(ep, 280).await;
                    }
                    if resolved_peer_name.is_none() && local_9876_open {
                        resolved_peer_name = probe_peer_hello("127.0.0.1:9876", 280).await;
                    }
                }

                let _ = tx.send(DiscoverySnapshot {
                    devices,
                    resolved_peer_name,
                    hotspot_available,
                    hotspot_connected,
                    hotspot_ssid,
                    usb_connected,
                });
            }
        });
    }

    /// Triggers background `[H] Connect Hotspot` association via Android `127.0.0.1:9875` / ADB.
    pub fn connect_hotspot_async(&mut self) {
        if self.is_connecting_hotspot {
            return;
        }
        let Ok(handle) = tokio::runtime::Handle::try_current() else {
            return;
        };

        self.is_connecting_hotspot = true;
        self.status_message = Some("Connecting 5 GHz hotspot…".to_string());
        let is_receiving_now = self.receive_armed && !self.receive_yielded_for_tx;
        let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
        self.hotspot_rx = Some(rx);

        handle.spawn(async move {
            let serial = tokio::task::spawn_blocking(move || {
                let devs = UsbTransport::list_adb_devices().ok()?;
                let first = devs.into_iter().find(|d| d.state == "device")?;
                let _ = UsbTransport::setup_adb_forward(&first.serial, 9875, 9875);
                if !is_receiving_now {
                    let _ = UsbTransport::remove_adb_reverse(&first.serial, 9876);
                    let _ = UsbTransport::setup_adb_forward(&first.serial, 9876, 9876);
                }
                Some(first.serial)
            })
            .await
            .ok()
            .flatten();

            let res = match WifiDirectTransport::discover_android_hotspot(serial.as_deref()).await {
                Some(config) => {
                    let ssid = config.ssid.clone();
                    match WifiDirectTransport::associate_wlan(&config).await {
                        Ok(()) => {
                            let cfg_clone = config.clone();
                            let _ = tokio::task::spawn_blocking(move || {
                                WifiDirectTransport::ensure_hotspot_probe_ip(&cfg_clone);
                            })
                            .await;
                            Ok(ssid)
                        }
                        Err(e) => Err(format!("Hotspot association failed: {}", e)),
                    }
                }
                None => Err("Hotspot control channel (9875) unavailable".to_string()),
            };
            let _ = tx.send(res);
        });
    }

    /// Refreshes cached saved link calibration profile for the active peer.
    pub fn refresh_saved_calibration(&mut self) {
        let mut found = None;
        for key in self.calibration_lookup_keys() {
            if let Some(cal) = get_saved_calibration(&key) {
                found = Some(cal);
                break;
            }
        }
        self.saved_calibration = found;
    }

    /// Clears saved calibration profile for the active peer.
    pub fn clear_calibration_action(&mut self) {
        for key in self.calibration_lookup_keys() {
            let _ = clear_saved_calibration(&key);
        }
        self.saved_calibration = None;
        self.calibration_result = None;
        self.status_message = Some("Saved link profile cleared".to_string());
    }

    /// Refreshes transfers in-memory without scanning `.meta.json` files on disk.
    pub fn refresh_active_transfers(&mut self) {
        let mut list = get_active_transfers();
        sort_transfers_deterministically(&mut list);
        self.cached_transfers = list;
        self.clamp_activity_selection();
    }

    /// Spawns background `.meta.json` + registry refresh for the Activity tab.
    pub fn refresh_activity_transfers_async(&mut self) {
        if self.transfers_rx.is_some() {
            return;
        }
        self.last_activity_refresh_at = Some(std::time::Instant::now());
        let Ok(handle) = tokio::runtime::Handle::try_current() else {
            let mut list = get_transfers();
            sort_transfers_deterministically(&mut list);
            self.cached_transfers = list;
            self.clamp_activity_selection();
            return;
        };

        let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
        self.transfers_rx = Some(rx);
        handle.spawn(async move {
            if let Ok(mut list) = tokio::task::spawn_blocking(get_transfers).await {
                sort_transfers_deterministically(&mut list);
                let _ = tx.send(list);
            }
        });
    }

    /// Starts sending the current `send_queue` from Hub immediately.
    pub fn start_send_queue(&mut self) {
        if self.send_queue.is_empty() {
            self.status_message = Some("Queue is empty — press [F] to browse files".to_string());
            return;
        }
        self.current_queue_index = 0;
        self.batch_total_bytes = 0;
        self.batch_usb_bytes = 0;
        self.batch_wifi_bytes = 0;
        self.batch_duration_secs = 0.0;
        self.completed_verdict = None;
        self.show_verdict_breakdown = false;
        self.show_engine_details = false;
        self.hub_overlay = HubOverlay::None;
        self.target_device_id = self.selected_device().map(|d| d.device_id);
        self.target_transport_pref = Some(self.selected_transport_pref());
        self.start_current_queue_item();
    }

    /// Starts sequential transfer for `send_queue[current_queue_index]` without blocking UI.
    pub fn start_current_queue_item(&mut self) {
        if self.current_queue_index >= self.send_queue.len() {
            return;
        }
        let file_path = self.send_queue[self.current_queue_index].clone();
        self.selected_file_path = Some(file_path.clone());
        let target_device_id = self.target_device_id;
        let pref = self
            .target_transport_pref
            .unwrap_or_else(|| self.selected_transport_pref());
        let explicit_addr = if self.peer_address_input.trim().is_empty() {
            None
        } else {
            Some(self.peer_address_input.trim().to_string())
        };

        self.is_starting_transfer = true;
        self.active_transfer_id = None;
        self.active_progress = None;
        self.active_peak_mbps = 0.0;
        self.active_is_outgoing = true;
        self.current_screen = Screen::Hub;

        let should_yield = self.receive_armed && !self.receive_yielded_for_tx;
        if should_yield {
            self.receive_yielded_for_tx = true;
        }

        self.status_message = Some(if self.send_queue.len() > 1 {
            format!(
                "Sending {}/{}: Handshaking…",
                self.current_queue_index + 1,
                self.send_queue.len()
            )
        } else {
            "Handshaking with peer…".to_string()
        });

        let Ok(handle) = tokio::runtime::Handle::try_current() else {
            return;
        };
        let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
        self.tx_start_rx = Some(rx);

        handle.spawn(async move {
            let _guard = RECEIVE_OP_LOCK.lock().await;
            if should_yield {
                yield_receive_listener_for_tx(true).await;
            }
            let res = start_transfer(file_path, None, target_device_id, pref, explicit_addr).await;
            let _ = tx.send(res.map(|h| h.transfer_id).map_err(|e| e.to_string()));
        });
    }

    /// Re-arms `:9876` listener if Receive is armed and was yielded for an outgoing transfer.
    fn maybe_rearm_receive_after_tx(&mut self) {
        if self.receive_armed && self.receive_yielded_for_tx {
            self.receive_yielded_for_tx = false;
            self.spawn_enter_receive_mode();
        }
    }

    fn spawn_enter_receive_mode(&mut self) {
        let Ok(handle) = tokio::runtime::Handle::try_current() else {
            return;
        };
        let dest_dir = self.settings.resolved_download_dir();
        let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
        self.receive_rx = Some(rx);
        handle.spawn(async move {
            let _guard = RECEIVE_OP_LOCK.lock().await;
            let res = enter_receive_mode(None, dest_dir)
                .await
                .map(|_| "Listening on 0.0.0.0:9876".to_string())
                .map_err(|e| e.to_string());
            let _ = tx.send(res);
        });
    }

    /// Arms persistent Receive mode on `0.0.0.0:9876`.
    pub fn start_receive_mode(&mut self) {
        if !self.receive_armed {
            self.receive_armed = true;
            self.receive_yielded_for_tx = false;
            self.receive_error = None;
            self.hub_show_send_while_armed = false;
            self.spawn_enter_receive_mode();
            self.status_message = Some("Listening for incoming transfers".to_string());
        }
    }

    /// Disarms persistent Receive mode and cleans up listeners off-thread.
    pub fn stop_receive_mode(&mut self) {
        if self.receive_armed {
            self.receive_armed = false;
            self.receive_yielded_for_tx = false;
            self.receive_error = None;
            self.hub_show_send_while_armed = false;
            if let Ok(handle) = tokio::runtime::Handle::try_current() {
                handle.spawn(async {
                    let _guard = RECEIVE_OP_LOCK.lock().await;
                    let _ = tokio::task::spawn_blocking(|| {
                        leave_receive_mode(None);
                    })
                    .await;
                });
            } else {
                leave_receive_mode(None);
            }
            self.status_message = Some("Receive listener stopped".to_string());
        }
    }

    /// Toggles persistent Receive mode.
    pub fn toggle_receive_mode(&mut self) {
        if self.receive_armed {
            self.stop_receive_mode();
        } else {
            self.start_receive_mode();
        }
    }

    /// Pauses active transfer.
    pub fn pause_active(&mut self) {
        if let Some(id) = self.active_transfer_id {
            pause_transfer(id);
            self.status_message = Some("Transfer paused".to_string());
        }
    }

    /// Resumes active paused transfer or first resumable item.
    pub fn resume_active(&mut self) {
        if let Some(id) = self.active_transfer_id {
            let pref = self.selected_transport_pref();
            self.resume_transfer_by_id(id, pref, true);
        }
    }

    /// Resumes a specific transfer ID without blocking the UI thread.
    pub fn resume_transfer_by_id(
        &mut self,
        id: Uuid,
        pref: TransportPreference,
        is_outgoing: bool,
    ) {
        self.completed_verdict = None;
        self.show_verdict_breakdown = false;
        self.active_transfer_id = Some(id);
        self.active_is_outgoing = is_outgoing;
        self.is_starting_transfer = true;
        self.current_screen = Screen::Hub;
        self.status_message = Some("Resuming transfer…".to_string());

        let should_yield = is_outgoing && self.receive_armed && !self.receive_yielded_for_tx;
        if should_yield {
            self.receive_yielded_for_tx = true;
        }

        let Ok(handle) = tokio::runtime::Handle::try_current() else {
            return;
        };
        let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
        self.tx_start_rx = Some(rx);
        handle.spawn(async move {
            let _guard = RECEIVE_OP_LOCK.lock().await;
            if should_yield {
                yield_receive_listener_for_tx(true).await;
            }
            let res = resume_transfer(Some(id), pref, None).await;
            let _ = tx.send(res.map(|h| h.transfer_id).map_err(|e| e.to_string()));
        });
    }

    /// Cancels active transfer cleanly.
    pub fn cancel_active(&mut self) {
        if let Some(id) = self.active_transfer_id {
            cancel_transfer(id);
            self.active_transfer_id = None;
            self.active_progress = None;
            self.is_starting_transfer = false;
            self.status_message = Some("Transfer cancelled".to_string());
            self.maybe_rearm_receive_after_tx();
        } else if self.is_starting_transfer {
            self.is_starting_transfer = false;
            self.tx_start_rx = None;
            self.status_message = Some("Transfer cancelled".to_string());
            self.maybe_rearm_receive_after_tx();
        }
    }

    /// Handles `[Enter]` on the selected Activity row.
    pub fn activate_selected_activity_row(&mut self) {
        let Some(summary) = self
            .filtered_activity_transfers()
            .get(self.selected_transfer_index)
            .cloned()
            .cloned()
        else {
            return;
        };

        match summary.status {
            TransferStatus::Paused | TransferStatus::Failed => {
                let pref = self.selected_transport_pref();
                let is_outgoing = summary.role == TransferRole::Sender;
                self.resume_transfer_by_id(summary.transfer_id, pref, is_outgoing);
            }
            TransferStatus::InProgress => {
                self.active_transfer_id = Some(summary.transfer_id);
                self.active_is_outgoing = summary.role == TransferRole::Sender;
                self.current_screen = Screen::Hub;
            }
            TransferStatus::Completed | TransferStatus::Cancelled => {
                self.open_activity_inspector();
            }
        }
    }

    /// Opens the inline Breakdown & Engine Logs Drawer for the highlighted Activity row.
    pub fn open_activity_inspector(&mut self) {
        let Some(summary) = self
            .filtered_activity_transfers()
            .get(self.selected_transfer_index)
            .cloned()
            .cloned()
        else {
            return;
        };

        let tid = summary.transfer_id;
        self.activity_inspector = Some(ActivityInspector {
            summary,
            report: None,
            log_lines: Vec::new(),
            log_scroll: 0,
            show_logs: false,
            loading: true,
        });

        let Ok(handle) = tokio::runtime::Handle::try_current() else {
            if let Some(ref mut insp) = self.activity_inspector {
                insp.report = load_bottleneck_report(tid);
                insp.log_lines = load_transfer_log_lines(tid, 300);
                insp.loading = false;
            }
            return;
        };

        let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
        self.inspector_rx = Some(rx);
        handle.spawn(async move {
            let loaded = tokio::task::spawn_blocking(move || {
                let report = load_bottleneck_report(tid);
                let logs = load_transfer_log_lines(tid, 300);
                (tid, report, logs)
            })
            .await;
            if let Ok(payload) = loaded {
                let _ = tx.send(payload);
            }
        });
    }

    /// Executes ephemeral `Combined` speed test on the Tune tab without hijacking Hub.
    pub fn run_benchmark_action(&mut self) {
        if self.is_benchmarking || self.is_calibrating {
            return;
        }
        let Ok(handle) = tokio::runtime::Handle::try_current() else {
            return;
        };

        self.is_benchmarking = true;
        self.benchmark_result = None;
        self.status_message = Some(format!(
            "Running {} MB speed test…",
            self.benchmark_size_mb
        ));

        let size = self.benchmark_size_mb;
        let device_id = self.selected_device().map(|d| d.device_id);
        let peer_addr = if self.peer_address_input.trim().is_empty() {
            None
        } else {
            Some(self.peer_address_input.trim().to_string())
        };
        let should_yield = self.receive_armed && !self.receive_yielded_for_tx;
        if should_yield {
            self.receive_yielded_for_tx = true;
        }

        let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
        self.benchmark_rx = Some(rx);

        handle.spawn(async move {
            let _guard = RECEIVE_OP_LOCK.lock().await;
            if should_yield {
                yield_receive_listener_for_tx(true).await;
            }
            let res = run_benchmark_with_address(
                device_id,
                peer_addr.as_deref(),
                TransportPreference::Combined,
                size,
            )
            .await;
            let _ = tx.send(res.map_err(|e| e.to_string()));
        });
    }

    /// Executes 10-step link calibration sweep on the Tune tab.
    pub fn run_calibration_action(&mut self) {
        if self.is_calibrating || self.is_benchmarking {
            return;
        }
        let Ok(handle) = tokio::runtime::Handle::try_current() else {
            return;
        };

        self.is_calibrating = true;
        self.calibration_progress = None;
        self.calibration_result = None;
        self.status_message = Some("Starting 10-step link calibration…".to_string());

        let device_id = self.selected_device().map(|d| d.device_id);
        let peer_addr = if self.peer_address_input.trim().is_empty() {
            None
        } else {
            Some(self.peer_address_input.trim().to_string())
        };
        let should_yield = self.receive_armed && !self.receive_yielded_for_tx;
        if should_yield {
            self.receive_yielded_for_tx = true;
        }

        let (res_tx, res_rx) = tokio::sync::mpsc::unbounded_channel();
        let (prog_tx, prog_rx) = tokio::sync::mpsc::unbounded_channel();
        self.calibration_rx = Some(res_rx);
        self.calibration_prog_rx = Some(prog_rx);

        struct TuiCalibrationCallback {
            tx: tokio::sync::mpsc::UnboundedSender<CalibrationProgressUpdate>,
        }

        impl CalibrationProgressCallback for TuiCalibrationCallback {
            fn on_progress(&self, update: CalibrationProgressUpdate) {
                let _ = self.tx.send(update);
            }
        }

        handle.spawn(async move {
            let _guard = RECEIVE_OP_LOCK.lock().await;
            if should_yield {
                yield_receive_listener_for_tx(true).await;
            }
            let callback = Box::new(TuiCalibrationCallback { tx: prog_tx });
            let res = run_calibration(device_id, peer_addr.as_deref(), Some(callback)).await;
            let _ = res_tx.send(res.map_err(|e| e.to_string()));
        });
    }

    /// Cancels active calibration sweep.
    pub fn cancel_calibration_action(&mut self) {
        if self.is_calibrating {
            for key in self.calibration_lookup_keys() {
                cancel_calibration(&key);
            }
            self.is_calibrating = false;
            self.calibration_prog_rx = None;
            self.status_message = Some("Cancelling calibration…".to_string());
            self.maybe_rearm_receive_after_tx();
        }
    }

    /// Periodic UI tick: drains background channels and polls live transfer progress without blocking.
    pub fn poll_active_progress(&mut self) {
        // 1. Drain background discovery snapshot
        if let Some(mut rx) = self.discovery_rx.take() {
            match rx.try_recv() {
                Ok(snap) => {
                    self.is_discovering = false;
                    self.cached_devices = snap.devices;
                    if let Some(name) = snap.resolved_peer_name {
                        self.resolved_peer_name = Some(name);
                    } else if self.cached_devices.is_empty() {
                        self.resolved_peer_name = None;
                    }
                    if !self.cached_devices.is_empty()
                        && self.selected_device_index >= self.cached_devices.len()
                    {
                        self.selected_device_index = 0;
                    }
                    self.hotspot_available = snap.hotspot_available;
                    self.hotspot_connected = snap.hotspot_connected;
                    self.hotspot_ssid = snap.hotspot_ssid;
                    self.usb_connected = snap.usb_connected;
                    self.refresh_saved_calibration();
                }
                Err(tokio::sync::mpsc::error::TryRecvError::Empty) => {
                    self.discovery_rx = Some(rx);
                }
                Err(tokio::sync::mpsc::error::TryRecvError::Disconnected) => {
                    self.is_discovering = false;
                }
            }
        } else if !self.is_benchmarking
            && !self.is_calibrating
            && self.active_transfer_id.is_none()
            && !self.is_starting_transfer
            && (self.current_screen == Screen::Hub || self.current_screen == Screen::Tune)
        {
            let should_refresh = self
                .last_discovery_at
                .map_or(true, |t| t.elapsed() >= Duration::from_secs(4));
            if should_refresh {
                self.refresh_devices_async();
            }
        }

        // 2. Drain Hotspot association result
        if let Some(mut rx) = self.hotspot_rx.take() {
            match rx.try_recv() {
                Ok(res) => {
                    self.is_connecting_hotspot = false;
                    match res {
                        Ok(ssid) => {
                            self.hotspot_connected = true;
                            self.hotspot_ssid = Some(ssid.clone());
                            self.status_message =
                                Some(format!("5 GHz Hotspot Connected ({})", ssid));
                            self.refresh_devices_async();
                        }
                        Err(err) => {
                            self.status_message = Some(err);
                        }
                    }
                }
                Err(tokio::sync::mpsc::error::TryRecvError::Empty) => {
                    self.hotspot_rx = Some(rx);
                }
                Err(tokio::sync::mpsc::error::TryRecvError::Disconnected) => {
                    self.is_connecting_hotspot = false;
                }
            }
        }

        // 3. Drain Receive bind result
        if let Some(mut rx) = self.receive_rx.take() {
            match rx.try_recv() {
                Ok(res) => match res {
                    Ok(msg) => {
                        self.receive_error = None;
                        self.status_message = Some(msg);
                    }
                    Err(err) => {
                        self.receive_armed = false;
                        self.receive_error = Some(err.clone());
                        self.status_message = Some(format!("Receive failed: {}", err));
                    }
                },
                Err(tokio::sync::mpsc::error::TryRecvError::Empty) => {
                    self.receive_rx = Some(rx);
                }
                Err(tokio::sync::mpsc::error::TryRecvError::Disconnected) => {}
            }
        }

        // 4. Drain outgoing transfer initiation result
        if let Some(mut rx) = self.tx_start_rx.take() {
            match rx.try_recv() {
                Ok(Ok(tid)) => {
                    self.active_transfer_id = Some(tid);
                    self.is_starting_transfer = false;
                    self.active_progress = get_progress(tid);
                }
                Ok(Err(err)) => {
                    self.is_starting_transfer = false;
                    self.active_transfer_id = None;
                    self.status_message = Some(format!("Transfer start failed: {}", err));
                    self.maybe_rearm_receive_after_tx();
                }
                Err(tokio::sync::mpsc::error::TryRecvError::Empty) => {
                    self.tx_start_rx = Some(rx);
                }
                Err(tokio::sync::mpsc::error::TryRecvError::Disconnected) => {
                    self.is_starting_transfer = false;
                }
            }
        }

        // 5. Drain Activity disk scan & inspector results
        if let Some(mut rx) = self.transfers_rx.take() {
            match rx.try_recv() {
                Ok(list) => {
                    self.cached_transfers = list;
                    self.clamp_activity_selection();
                }
                Err(tokio::sync::mpsc::error::TryRecvError::Empty) => {
                    self.transfers_rx = Some(rx);
                }
                Err(tokio::sync::mpsc::error::TryRecvError::Disconnected) => {}
            }
        }

        if let Some(mut rx) = self.inspector_rx.take() {
            match rx.try_recv() {
                Ok((tid, report, logs)) => {
                    if let Some(ref mut insp) = self.activity_inspector {
                        if insp.summary.transfer_id == tid {
                            insp.report = report;
                            insp.log_lines = logs;
                            insp.loading = false;
                        }
                    }
                }
                Err(tokio::sync::mpsc::error::TryRecvError::Empty) => {
                    self.inspector_rx = Some(rx);
                }
                Err(tokio::sync::mpsc::error::TryRecvError::Disconnected) => {
                    if let Some(ref mut insp) = self.activity_inspector {
                        insp.loading = false;
                    }
                }
            }
        }

        if let Some(mut rx) = self.verdict_report_rx.take() {
            match rx.try_recv() {
                Ok((tid, report)) => {
                    if let Some(ref mut verdict) = self.completed_verdict {
                        if verdict.transfer_id == tid {
                            if let Some(ref r) = report {
                                verdict.peak_mbps =
                                    verdict.peak_mbps.max(r.peak_throughput_mbps);
                                if r.avg_throughput_mbps > 0.01 && verdict.file_count <= 1 {
                                    verdict.avg_mbps = r.avg_throughput_mbps;
                                }
                            }
                            verdict.report = report;
                        }
                    }
                }
                Err(tokio::sync::mpsc::error::TryRecvError::Empty) => {
                    self.verdict_report_rx = Some(rx);
                }
                Err(tokio::sync::mpsc::error::TryRecvError::Disconnected) => {}
            }
        }

        // 6. Refresh active in-memory transfers (skip disk `.meta.json` scans off Activity)
        if self.current_screen == Screen::Activity {
            let should_scan = self
                .last_activity_refresh_at
                .map_or(true, |t| t.elapsed() >= Duration::from_secs(1));
            if should_scan {
                self.refresh_activity_transfers_async();
            }
        } else {
            self.refresh_active_transfers();
            if !self.is_benchmarking && !self.is_calibrating {
                if let Some(in_prog) = self
                    .cached_transfers
                    .iter()
                    .find(|t| {
                        t.status == TransferStatus::InProgress
                            && t.file_name != "benchmark_payload.bin"
                    })
                    .cloned()
                {
                    let current_is_done = self.active_progress.as_ref().map_or(true, |p| {
                        matches!(
                            p.status,
                            TransferStatus::Completed
                                | TransferStatus::Failed
                                | TransferStatus::Cancelled
                        )
                    });

                    if self.active_transfer_id != Some(in_prog.transfer_id)
                        && (current_is_done || self.active_transfer_id.is_none())
                    {
                        self.active_transfer_id = Some(in_prog.transfer_id);
                        self.active_is_outgoing = in_prog.role == TransferRole::Sender;
                        self.active_peak_mbps = 0.0;
                        self.completed_verdict = None;
                        self.is_starting_transfer = false;
                    }
                } else if self.receive_armed && self.active_transfer_id.is_none() {
                    // Catch fast incoming transfers that completed between 250ms polls
                    if let Some(done_rx) = self
                        .cached_transfers
                        .iter()
                        .find(|t| {
                            t.role == TransferRole::Receiver
                                && t.status == TransferStatus::Completed
                                && t.file_name != "benchmark_payload.bin"
                                && !self.seen_completed_ids.contains(&t.transfer_id)
                        })
                        .cloned()
                    {
                        self.active_transfer_id = Some(done_rx.transfer_id);
                        self.active_is_outgoing = false;
                    }
                }
            }
        }

        // 7. Poll live transfer progress & handle completion / failure / batch advance
        if let Some(id) = self.active_transfer_id {
            if let Some(p) = get_progress(id) {
                let cur_mbps = p.aggregate_throughput_bps / (1024.0 * 1024.0);
                if cur_mbps > self.active_peak_mbps {
                    self.active_peak_mbps = cur_mbps;
                }

                if p.status == TransferStatus::Completed {
                    self.seen_completed_ids.insert(id);
                    if self.active_is_outgoing {
                        self.batch_total_bytes += p.file_size;
                        self.batch_usb_bytes += p.usb_bytes_transferred;
                        self.batch_wifi_bytes += p.wifi_bytes_transferred;
                        self.batch_duration_secs += p.duration_seconds;

                        if self.current_queue_index + 1 < self.send_queue.len() {
                            self.current_queue_index += 1;
                            self.start_current_queue_item();
                            return;
                        }
                    }

                    let file_count = if self.active_is_outgoing && self.send_queue.len() > 1 {
                        self.send_queue.len()
                    } else {
                        1
                    };
                    let total_bytes = if file_count > 1 {
                        self.batch_total_bytes
                    } else {
                        p.file_size
                    };
                    let duration_secs = if file_count > 1 {
                        self.batch_duration_secs.max(0.05)
                    } else {
                        p.duration_seconds.max(0.05)
                    };
                    let usb_bytes = if file_count > 1 {
                        self.batch_usb_bytes
                    } else {
                        p.usb_bytes_transferred
                    };
                    let wifi_bytes = if file_count > 1 {
                        self.batch_wifi_bytes
                    } else {
                        p.wifi_bytes_transferred
                    };
                    let avg_mbps = if file_count > 1 {
                        (total_bytes as f64 / (1024.0 * 1024.0)) / duration_secs
                    } else {
                        p.aggregate_throughput_bps / (1024.0 * 1024.0)
                    };
                    let usb_mbps = if file_count > 1 {
                        (usb_bytes as f64 / (1024.0 * 1024.0)) / duration_secs
                    } else {
                        p.usb_throughput_bps / (1024.0 * 1024.0)
                    };
                    let wifi_mbps = if file_count > 1 {
                        (wifi_bytes as f64 / (1024.0 * 1024.0)) / duration_secs
                    } else {
                        p.wifi_throughput_bps / (1024.0 * 1024.0)
                    };
                    let display_name = if file_count > 1 {
                        format!("{} (+{} more)", p.file_name, file_count - 1)
                    } else {
                        p.file_name.clone()
                    };

                    let report = load_bottleneck_report(id);
                    let peak_mbps = report
                        .as_ref()
                        .map(|r| r.peak_throughput_mbps)
                        .unwrap_or(0.0)
                        .max(self.active_peak_mbps)
                        .max(avg_mbps);

                    let verdict_peer = p
                        .peer_name
                        .as_deref()
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(str::to_string)
                        .unwrap_or_else(|| self.active_peer_name());

                    self.completed_verdict = Some(CompletedVerdict {
                        transfer_id: id,
                        file_name: display_name,
                        total_bytes,
                        file_count,
                        duration_secs,
                        avg_mbps,
                        peak_mbps,
                        usb_mbps,
                        wifi_mbps,
                        usb_bytes,
                        wifi_bytes,
                        peer_name: verdict_peer,
                        is_outgoing: self.active_is_outgoing,
                        report: report.clone(),
                    });

                    if report.is_none() {
                        if let Ok(handle) = tokio::runtime::Handle::try_current() {
                            let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
                            self.verdict_report_rx = Some(rx);
                            handle.spawn(async move {
                                // Brief wait for async telemetry export flush
                                tokio::time::sleep(Duration::from_millis(120)).await;
                                if let Ok(r) =
                                    tokio::task::spawn_blocking(move || load_bottleneck_report(id))
                                        .await
                                {
                                    let _ = tx.send((id, r));
                                }
                            });
                        }
                    }

                    self.active_transfer_id = None;
                    self.active_progress = None;
                    self.is_starting_transfer = false;
                    self.show_verdict_breakdown = false;
                    if self.active_is_outgoing {
                        self.send_queue.clear();
                        self.selected_file_path = None;
                        self.current_queue_index = 0;
                        self.queue_selected_index = 0;
                    }
                    self.status_message = Some("Verified complete".to_string());
                    self.maybe_rearm_receive_after_tx();
                } else if p.status == TransferStatus::Failed {
                    let err = get_transfer_error(id).unwrap_or_else(|| "Unknown error".to_string());
                    self.status_message = Some(format!("Failed: {} ({})", p.file_name, err));
                    self.active_transfer_id = None;
                    self.active_progress = None;
                    self.is_starting_transfer = false;
                    self.maybe_rearm_receive_after_tx();
                } else if p.status == TransferStatus::Cancelled {
                    self.active_transfer_id = None;
                    self.active_progress = None;
                    self.is_starting_transfer = false;
                    self.status_message = Some("Transfer cancelled".to_string());
                    self.maybe_rearm_receive_after_tx();
                } else {
                    self.is_starting_transfer = false;
                    self.active_progress = Some(p);
                }
            }
        }

        // 8. Drain Benchmark & Calibration updates
        if let Some(mut rx) = self.benchmark_rx.take() {
            match rx.try_recv() {
                Ok(res) => {
                    self.is_benchmarking = false;
                    match res {
                        Ok(b) => {
                            self.status_message = Some(format!(
                                "Speed test complete: {:.1} MB/s avg",
                                b.avg_speed_mbps
                            ));
                            self.benchmark_result = Some(b);
                        }
                        Err(e) => {
                            self.status_message = Some(format!("Speed test failed: {}", e));
                        }
                    }
                    self.maybe_rearm_receive_after_tx();
                }
                Err(tokio::sync::mpsc::error::TryRecvError::Empty) => {
                    self.benchmark_rx = Some(rx);
                }
                Err(tokio::sync::mpsc::error::TryRecvError::Disconnected) => {
                    self.is_benchmarking = false;
                    self.maybe_rearm_receive_after_tx();
                }
            }
        }

        if let Some(mut prog_rx) = self.calibration_prog_rx.take() {
            while let Ok(update) = prog_rx.try_recv() {
                self.calibration_progress = Some(update);
            }
            if self.is_calibrating {
                self.calibration_prog_rx = Some(prog_rx);
            }
        }

        if let Some(mut rx) = self.calibration_rx.take() {
            match rx.try_recv() {
                Ok(res) => {
                    self.is_calibrating = false;
                    self.calibration_prog_rx = None;
                    match res {
                        Ok(cal) => {
                            self.status_message = Some(format!(
                                "Calibration complete: {:.1} MB/s optimal",
                                cal.best_speed_mbps
                            ));
                            self.calibration_result = Some(cal);
                            self.refresh_saved_calibration();
                        }
                        Err(e) => {
                            self.status_message =
                                Some(format!("Calibration stopped: {}", e));
                        }
                    }
                    self.maybe_rearm_receive_after_tx();
                }
                Err(tokio::sync::mpsc::error::TryRecvError::Empty) => {
                    self.calibration_rx = Some(rx);
                }
                Err(tokio::sync::mpsc::error::TryRecvError::Disconnected) => {
                    self.is_calibrating = false;
                    self.calibration_prog_rx = None;
                    self.maybe_rearm_receive_after_tx();
                }
            }
        }
    }

    /// Switches directly to a top-level workspace or sub-view without tearing down Receive.
    pub fn navigate_to(&mut self, screen: Screen) {
        self.current_screen = screen;
        self.hub_overlay = HubOverlay::None;
        self.input_target = InputTarget::None;

        match screen {
            Screen::Hub => {
                self.refresh_saved_calibration();
            }
            Screen::Activity => {
                self.activity_inspector = None;
                self.refresh_activity_transfers_async();
            }
            Screen::Tune => {
                self.refresh_saved_calibration();
            }
            Screen::Settings => {}
            Screen::FileBrowser => {
                self.refresh_browser_entries();
            }
        }
    }

    fn save_settings_persisted(&self) {
        if let Some(ref custom_path) = self.settings_path_override {
            let _ = self.settings.save_to_path(custom_path);
        } else {
            let _ = self.settings.save();
        }
    }

    /// Cycles or begins editing the currently highlighted Settings row.
    pub fn activate_current_setting(&mut self) {
        let field = SettingsField::ALL[self.settings_index];
        match field {
            SettingsField::DeviceName => {
                self.edit_buffer = self.settings.device_name.clone();
                self.input_target = InputTarget::SettingsDeviceName;
            }
            SettingsField::DownloadDir => {
                self.edit_buffer = self.settings.download_dir.clone();
                self.input_target = InputTarget::SettingsDownloadDir;
            }
            SettingsField::TransportPref => {
                let idx = TRANSPORT_PREF_OPTIONS
                    .iter()
                    .position(|&opt| opt == self.settings.transport_pref)
                    .unwrap_or(0);
                let next = TRANSPORT_PREF_OPTIONS[(idx + 1) % TRANSPORT_PREF_OPTIONS.len()];
                self.settings.transport_pref = next.to_string();
                self.selected_transport_index = (idx + 1) % TRANSPORT_MODES.len();
                self.save_settings_persisted();
                self.status_message = Some(format!("Default transport: {}", next));
            }
            SettingsField::P2pBand => {
                let idx = P2P_BAND_OPTIONS
                    .iter()
                    .position(|&opt| opt == self.settings.p2p_band)
                    .unwrap_or(0);
                let next = P2P_BAND_OPTIONS[(idx + 1) % P2P_BAND_OPTIONS.len()];
                self.settings.p2p_band = next.to_string();
                self.save_settings_persisted();
                self.status_message = Some(format!("Wi-Fi Direct band: {}", next));
            }
            SettingsField::PollInterval => {
                let idx = POLL_INTERVAL_OPTIONS
                    .iter()
                    .position(|&ms| ms == self.settings.poll_interval_ms)
                    .unwrap_or(1);
                let next = POLL_INTERVAL_OPTIONS[(idx + 1) % POLL_INTERVAL_OPTIONS.len()];
                self.settings.poll_interval_ms = next;
                self.save_settings_persisted();
                self.status_message = Some(format!("Progress poll interval: {} ms", next));
            }
        }
    }

    /// Commits an active inline text edit (`Settings` or `Tune`).
    pub fn commit_inline_edit(&mut self) {
        match self.input_target {
            InputTarget::SettingsDeviceName => {
                let trimmed = self.edit_buffer.trim().to_string();
                if trimmed.is_empty() {
                    self.status_message = Some("Device name cannot be empty".to_string());
                } else {
                    self.settings.device_name = trimmed.clone();
                    set_local_device_name(trimmed.clone());
                    self.save_settings_persisted();
                    self.status_message = Some(format!("Device name saved: {}", trimmed));
                }
                self.input_target = InputTarget::None;
                self.edit_buffer.clear();
            }
            InputTarget::SettingsDownloadDir => {
                match validate_download_dir(&self.edit_buffer) {
                    Ok(valid_path) => {
                        let path_str = valid_path.to_string_lossy().to_string();
                        self.settings.download_dir = path_str.clone();
                        self.save_settings_persisted();
                        self.input_target = InputTarget::None;
                        self.edit_buffer.clear();
                        self.status_message = Some(format!("Download folder: {}", path_str));
                        if self.receive_armed && !self.receive_yielded_for_tx {
                            // Restart listener cleanly onto new folder
                            if let Ok(handle) = tokio::runtime::Handle::try_current() {
                                let dest_dir = valid_path;
                                let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
                                self.receive_rx = Some(rx);
                                handle.spawn(async move {
                                    let _guard = RECEIVE_OP_LOCK.lock().await;
                                    let _ = tokio::task::spawn_blocking(|| {
                                        leave_receive_mode(None);
                                    })
                                    .await;
                                    let res = enter_receive_mode(None, dest_dir)
                                        .await
                                        .map(|_| "Listening updated to new folder".to_string())
                                        .map_err(|e| e.to_string());
                                    let _ = tx.send(res);
                                });
                            }
                        }
                    }
                    Err(err) => {
                        self.status_message = Some(err);
                    }
                }
            }
            InputTarget::TunePeerAddress => {
                self.peer_address_input = self.edit_buffer.trim().to_string();
                self.input_target = InputTarget::None;
                self.edit_buffer.clear();
                self.refresh_saved_calibration();
                self.status_message = Some(if self.peer_address_input.is_empty() {
                    "Target peer address: Auto-detect".to_string()
                } else {
                    format!("Target peer address: {}", self.peer_address_input)
                });
            }
            InputTarget::None => {}
        }
    }

    /// Cancels an active inline edit without modifying saved state.
    pub fn cancel_inline_edit(&mut self) {
        self.input_target = InputTarget::None;
        self.edit_buffer.clear();
    }

    /// Syncs Hub transport selector with `settings.transport_pref` label.
    pub fn apply_transport_index(&mut self, idx: usize) {
        if idx < TRANSPORT_MODES.len() {
            self.selected_transport_index = idx;
            let pref = TRANSPORT_MODES[idx].2;
            self.target_transport_pref = Some(pref);
            self.status_message = Some(format!(
                "Transport: {}",
                transport_pref_to_str(pref)
            ));
        }
    }

    pub fn next_activity_tab(&mut self) {
        self.activity_tab = self.activity_tab.next();
        self.selected_transfer_index = 0;
        self.clamp_activity_selection();
    }

    pub fn prev_activity_tab(&mut self) {
        self.activity_tab = self.activity_tab.prev();
        self.selected_transfer_index = 0;
        self.clamp_activity_selection();
    }
}

/// Deterministic sort order for transfer rows so cursor selection remains stable across ticks.
pub fn sort_transfers_deterministically(list: &mut [turbotransfer_core::transfer::TransferSummary]) {
    list.sort_by(|a, b| {
        let rank = |s: TransferStatus| -> u8 {
            match s {
                TransferStatus::InProgress => 0,
                TransferStatus::Paused => 1,
                TransferStatus::Failed => 2,
                TransferStatus::Completed => 3,
                TransferStatus::Cancelled => 4,
            }
        };
        rank(a.status)
            .cmp(&rank(b.status))
            .then_with(|| a.file_name.to_lowercase().cmp(&b.file_name.to_lowercase()))
            .then_with(|| a.transfer_id.cmp(&b.transfer_id))
    });
}
