use serde::Deserialize;
use turbotransfer_core::transfer::default_data_dir;
use turbotransfer_core::util::telemetry::{get_telemetry, BottleneckReport, TransferEvent};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct PipelineStageUi {
    pub key: &'static str,
    pub label: &'static str,
    pub speed_mbps: f64,
    pub fraction: f32,
    pub is_bottleneck: bool,
}

#[derive(Debug, Clone)]
pub struct BottleneckInsightUi {
    pub headline: String,
    pub detail: String,
    pub is_healthy: bool,
    pub suggest_tune: bool,
    pub stages: Vec<PipelineStageUi>,
    pub recommendations: Vec<String>,
}

#[derive(Deserialize)]
struct FullExportOwned {
    report: BottleneckReport,
    #[serde(default)]
    events: Vec<TransferEvent>,
}

/// Loads `BottleneckReport` from in-memory telemetry or exported JSON logs on disk.
pub fn load_bottleneck_report(transfer_id: Uuid) -> Option<BottleneckReport> {
    if let Some(telemetry) = get_telemetry(transfer_id) {
        return Some(telemetry.generate_report());
    }

    let json_path = default_data_dir()
        .join("logs")
        .join(format!("{}.json", transfer_id));
    let content = std::fs::read_to_string(json_path).ok()?;

    if let Ok(full) = serde_json::from_str::<FullExportOwned>(&content) {
        return Some(full.report);
    }
    serde_json::from_str::<BottleneckReport>(&content).ok()
}

/// Formats a `TransferEvent` into a compact single-line telemetry row.
fn format_event_line(relative_ms: u64, level: &str, stage: &str, channel: &str, msg: &str) -> String {
    format!(
        "{:>6}ms │ {:<5} │ {:<11} │ {:<12} │ {}",
        relative_ms, level, stage, channel, msg
    )
}

/// Loads transfer engine log lines from core `get_transfer_logs`, exported JSON, or `.log` file.
pub fn load_transfer_log_lines(transfer_id: Uuid, max_events: usize) -> Vec<String> {
    let ffi_events = turbotransfer_core::get_transfer_logs(
        transfer_id.to_string(),
        Some(max_events.min(u32::MAX as usize) as u32),
    );
    if !ffi_events.is_empty() {
        return ffi_events
            .into_iter()
            .map(|ev| {
                format_event_line(
                    ev.relative_ms,
                    &ev.level,
                    &ev.stage,
                    &ev.channel,
                    &ev.message,
                )
            })
            .collect();
    }

    let logs_dir = default_data_dir().join("logs");
    let json_path = logs_dir.join(format!("{}.json", transfer_id));
    if let Ok(content) = std::fs::read_to_string(&json_path) {
        if let Ok(full) = serde_json::from_str::<FullExportOwned>(&content) {
            if !full.events.is_empty() {
                return full
                    .events
                    .into_iter()
                    .take(max_events)
                    .map(|ev| {
                        format_event_line(
                            ev.relative_ms,
                            &ev.level.to_string(),
                            &ev.stage.to_string(),
                            &ev.channel,
                            &ev.message,
                        )
                    })
                    .collect();
            }
        }
    }

    let log_path = logs_dir.join(format!("{}.log", transfer_id));
    if let Ok(content) = std::fs::read_to_string(&log_path) {
        let lines: Vec<String> = content.lines().map(|l| l.to_string()).collect();
        if !lines.is_empty() {
            return lines.into_iter().take(max_events).collect();
        }
    }

    Vec::new()
}

/// Translates `BottleneckReport` into plain-English insights and normalized 4-stage pipeline bars.
pub fn summarize_bottleneck(report: Option<&BottleneckReport>, peer_name: &str) -> BottleneckInsightUi {
    let clean_peer = if peer_name.trim().is_empty() {
        "peer"
    } else {
        peer_name.trim()
    };

    let Some(report) = report else {
        return BottleneckInsightUi {
            headline: "Transfer completed".to_string(),
            detail: "Verified end-to-end with hardware checksums.".to_string(),
            is_healthy: true,
            suggest_tune: false,
            stages: Vec::new(),
            recommendations: Vec::new(),
        };
    };

    let code = report.primary_bottleneck.as_str();
    let is_healthy = code == "BALANCED_WIRE_SPEED"
        || (code == "NETWORK_BANDWIDTH_LIMIT" && report.avg_throughput_mbps >= 45.0);
    let suggest_tune = matches!(
        code,
        "NETWORK_BANDWIDTH_LIMIT"
            | "NETWORK_LATENCY_JITTER"
            | "RECEIVER_FLOW_CONTROL_BACKPRESSURE"
            | "NETWORK_PACKET_CORRUPTION_OR_DROP"
    );

    let headline = match code {
        "RECEIVER_DISK_WRITE_BOTTLENECK" => format!("Storage-limited on {}", clean_peer),
        "SENDER_DISK_READ_BOTTLENECK" => "Reading from this device slowed the link".to_string(),
        "NETWORK_PACKET_CORRUPTION_OR_DROP" => "Link drops trimmed peak speed".to_string(),
        "RECEIVER_FLOW_CONTROL_BACKPRESSURE" => {
            format!("{} couldn't drain packets fast enough", clean_peer)
        }
        "NETWORK_LATENCY_JITTER" => "Signal jitter held back the link".to_string(),
        "CPU_CHECKSUM_BOTTLENECK" => "Checksum verification saturated CPU".to_string(),
        "BALANCED_WIRE_SPEED" => "Both links ran cleanly at full speed".to_string(),
        "NETWORK_BANDWIDTH_LIMIT" => {
            if report.channels.len() > 1 {
                "Link capacity set the pace · Storage had headroom".to_string()
            } else {
                "Single-link bandwidth set the pace".to_string()
            }
        }
        _ => format!(
            "Transfer completed at {:.1} MB/s",
            report.avg_throughput_mbps
        ),
    };

    let detail = match code {
        "RECEIVER_DISK_WRITE_BOTTLENECK" => format!(
            "Network links had headroom, while disk writes on {} set the pace.",
            clean_peer
        ),
        "SENDER_DISK_READ_BOTTLENECK" => {
            "Network links waited for source storage reads on this device.".to_string()
        }
        "NETWORK_PACKET_CORRUPTION_OR_DROP" => {
            "Some chunks were retried after a link drop. Check USB cable seating or 5 GHz proximity."
                .to_string()
        }
        "RECEIVER_FLOW_CONTROL_BACKPRESSURE" => {
            "Tune can test larger chunks or calmer window presets for this device pair."
                .to_string()
        }
        "NETWORK_LATENCY_JITTER" => {
            "Round-trip latency varied over wireless. Running Tune may recover throughput."
                .to_string()
        }
        "CPU_CHECKSUM_BOTTLENECK" => {
            "Hardware hashing reached CPU ceiling during high-throughput streaming.".to_string()
        }
        "BALANCED_WIRE_SPEED" => {
            "Disk I/O, verification, and network links stayed balanced with zero stalls.".to_string()
        }
        _ => report
            .recommendations
            .first()
            .cloned()
            .unwrap_or_else(|| "Disk I/O stayed ahead of the active transport links.".to_string()),
    };

    let raw_stages = [
        ("read", "Read", report.sender_disk_read_mbps),
        ("verify", "Verify", report.sender_checksum_mbps),
        ("links", "Links", report.avg_throughput_mbps),
        ("write", "Write", report.receiver_disk_write_mbps),
    ];

    let max_speed = raw_stages
        .iter()
        .map(|(_, _, spd)| *spd)
        .fold(1.0_f64, f64::max)
        .max(1.0);

    let bottleneck_key = match code {
        "SENDER_DISK_READ_BOTTLENECK" => "read",
        "CPU_CHECKSUM_BOTTLENECK" => "verify",
        "RECEIVER_DISK_WRITE_BOTTLENECK" => "write",
        "BALANCED_WIRE_SPEED" => "",
        _ => "links",
    };

    let stages = raw_stages
        .iter()
        .map(|&(key, label, speed)| {
            let fraction = if speed <= 0.01 {
                0.08
            } else {
                (speed / max_speed).clamp(0.08, 1.0) as f32
            };
            PipelineStageUi {
                key,
                label,
                speed_mbps: speed,
                fraction,
                is_bottleneck: key == bottleneck_key,
            }
        })
        .collect();

    BottleneckInsightUi {
        headline,
        detail,
        is_healthy,
        suggest_tune,
        stages,
        recommendations: report.recommendations.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn sample_report(code: &str, avg: f64, read: f64, verify: f64, write: f64) -> BottleneckReport {
        BottleneckReport {
            transfer_id: Uuid::new_v4().to_string(),
            file_name: "video.mp4".to_string(),
            file_size: 100 * 1024 * 1024,
            role: "Sender".to_string(),
            total_duration_ms: 1200,
            avg_throughput_mbps: avg,
            peak_throughput_mbps: avg * 1.1,
            sender_disk_read_mbps: read,
            sender_disk_read_avg_us: 1000.0,
            sender_disk_read_p95_us: 1500.0,
            sender_checksum_mbps: verify,
            sender_checksum_avg_us: 500.0,
            receiver_disk_write_mbps: write,
            receiver_disk_write_avg_us: 1200.0,
            receiver_disk_write_p95_us: 2000.0,
            receiver_max_queue_depth: 4,
            receiver_finalize_ms: 12,
            channels: Vec::new(),
            stage_durations_pct: HashMap::new(),
            primary_bottleneck: code.to_string(),
            recommendations: vec!["Rec 1".to_string()],
        }
    }

    #[test]
    fn test_bottleneck_translation_parity() {
        let r_ok = sample_report("BALANCED_WIRE_SPEED", 82.5, 450.0, 900.0, 0.0);
        let ui_ok = summarize_bottleneck(Some(&r_ok), "OnePlus 13");
        assert!(ui_ok.is_healthy);
        assert_eq!(ui_ok.headline, "Both links ran cleanly at full speed");
        assert!(ui_ok.stages.iter().all(|s| !s.is_bottleneck));

        let r_disk = sample_report("RECEIVER_DISK_WRITE_BOTTLENECK", 38.0, 300.0, 800.0, 38.0);
        let ui_disk = summarize_bottleneck(Some(&r_disk), "OnePlus 13");
        assert!(!ui_disk.is_healthy);
        assert_eq!(ui_disk.headline, "Storage-limited on OnePlus 13");
        assert!(ui_disk
            .stages
            .iter()
            .find(|s| s.key == "write")
            .unwrap()
            .is_bottleneck);
    }
}
