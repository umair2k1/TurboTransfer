pub mod activity;
pub mod file_browser;
pub mod hub;
pub mod settings;
pub mod tune;

use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use ratatui::Frame;
use turbotransfer_core::manifest::TransferStatus;
use turbotransfer_core::transfer::TransferProgress;

use crate::app::{AppState, HubOverlay, Screen};
use crate::telemetry::BottleneckInsightUi;

pub fn render_ui(f: &mut Frame, app: &AppState) {
    let size = f.area();

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(2), // Top Workspace Bar + hairline
            Constraint::Min(10),   // Main Viewport
            Constraint::Length(2), // Hairline + Bottom Keybinding Strip
        ])
        .split(size);

    render_top_bar(f, app, chunks[0]);

    match app.current_screen {
        Screen::Hub => hub::render_hub(f, app, chunks[1], size),
        Screen::Activity => activity::render_activity(f, app, chunks[1]),
        Screen::Tune => tune::render_tune(f, app, chunks[1]),
        Screen::Settings => settings::render_settings(f, app, chunks[1]),
        Screen::FileBrowser => file_browser::render_file_browser(f, app, chunks[1]),
    }

    render_footer(f, app, chunks[2]);
}

fn render_top_bar(f: &mut Frame, app: &AppState, area: Rect) {
    let mut left_spans: Vec<Span> = vec![Span::raw(" ")];

    for (idx, &(scr, num, label)) in Screen::TOP_TABS.iter().enumerate() {
        let is_active = app.current_screen == scr
            || (app.current_screen == Screen::FileBrowser && scr == Screen::Hub);
        if idx > 0 {
            left_spans.push(Span::raw("   "));
        }
        if is_active {
            left_spans.push(Span::styled(
                format!("[{}] ", num),
                Style::default().fg(Color::DarkGray),
            ));
            left_spans.push(Span::styled(
                label,
                Style::default()
                    .fg(Color::White)
                    .add_modifier(Modifier::BOLD | Modifier::UNDERLINED),
            ));
        } else {
            left_spans.push(Span::styled(
                format!("[{}] ", num),
                Style::default().fg(Color::DarkGray),
            ));
            left_spans.push(Span::styled(label, Style::default().fg(Color::Gray)));
        }
    }

    let mut right_spans: Vec<Span> = Vec::new();

    // Compact live transfer pill when viewing Activity / Tune / Settings during active transfer
    if app.current_screen != Screen::Hub {
        if let Some(ref p) = app.active_progress {
            if matches!(
                p.status,
                TransferStatus::InProgress | TransferStatus::Paused
            ) {
                let speed = p.aggregate_throughput_bps / (1024.0 * 1024.0);
                let dir = if app.active_is_outgoing { "TX" } else { "RX" };
                let label = if p.status == TransferStatus::Paused {
                    format!("● {} Paused {:.0}%  │  ", dir, p.percent)
                } else {
                    format!("● {} {:.0}% · {:.1} MB/s  │  ", dir, p.percent, speed)
                };
                right_spans.push(Span::styled(
                    label,
                    Style::default()
                        .fg(Color::Yellow)
                        .add_modifier(Modifier::BOLD),
                ));
            }
        }
    }

    if app.has_peer() {
        right_spans.push(Span::styled("Linked to ", Style::default().fg(Color::Gray)));
        right_spans.push(Span::styled(
            app.active_peer_name(),
            Style::default()
                .fg(Color::White)
                .add_modifier(Modifier::BOLD),
        ));
        right_spans.push(Span::styled(
            format!(" · {}", app.active_peer_transport_summary()),
            Style::default().fg(Color::Gray),
        ));
    } else {
        right_spans.push(Span::styled(
            "Looking for a device",
            Style::default().fg(Color::DarkGray),
        ));
    }

    if app.saved_calibration.is_some() {
        right_spans.push(Span::styled(
            "  Tuned",
            Style::default()
                .fg(Color::Green)
                .add_modifier(Modifier::BOLD),
        ));
    }

    if app.receive_armed {
        if app.receive_yielded_for_tx {
            right_spans.push(Span::styled(
                "  ● Listening (Paused)",
                Style::default()
                    .fg(Color::Yellow)
                    .add_modifier(Modifier::BOLD),
            ));
        } else {
            right_spans.push(Span::styled(
                "  ● Listening",
                Style::default()
                    .fg(Color::Green)
                    .add_modifier(Modifier::BOLD),
            ));
        }
    }
    right_spans.push(Span::raw(" "));

    let left_len: usize = left_spans.iter().map(|s| s.content.chars().count()).sum();
    let right_len: usize = right_spans.iter().map(|s| s.content.chars().count()).sum();
    let avail = area.width as usize;

    let mut top_spans = left_spans;
    if avail > left_len + right_len + 2 {
        let gap = avail - left_len - right_len;
        top_spans.push(Span::raw(" ".repeat(gap)));
        top_spans.extend(right_spans);
    } else if avail > left_len + 18 {
        // Fit compact listening badge even on narrow panes
        if app.receive_armed {
            let badge = " ● Listening ";
            let gap = avail.saturating_sub(left_len + badge.chars().count());
            top_spans.push(Span::raw(" ".repeat(gap)));
            top_spans.push(Span::styled(
                badge,
                Style::default()
                    .fg(if app.receive_yielded_for_tx {
                        Color::Yellow
                    } else {
                        Color::Green
                    })
                    .add_modifier(Modifier::BOLD),
            ));
        }
    }

    let lines = vec![
        Line::from(top_spans),
        Line::from(Span::styled(
            hairline(area.width as usize),
            Style::default().fg(Color::DarkGray),
        )),
    ];

    f.render_widget(Paragraph::new(lines), area);
}

fn render_footer(f: &mut Frame, app: &AppState, area: Rect) {
    let mut left: Vec<Span> = vec![Span::raw(" ")];

    if app.is_editing() {
        left.extend(hint_pair("[Enter]", "Save", Color::Yellow));
        left.extend(hint_pair("[Esc]", "Cancel", Color::DarkGray));
    } else {
        match app.current_screen {
            Screen::Hub => match app.hub_overlay {
                HubOverlay::PeerSelector => {
                    left.extend(hint_pair("[↑/↓]", "Select", Color::DarkGray));
                    left.extend(hint_pair("[R]", "Refresh", Color::DarkGray));
                    left.extend(hint_pair("[Enter]", "Choose", Color::Yellow));
                    left.extend(hint_pair("[Esc]", "Close", Color::DarkGray));
                }
                HubOverlay::TransportSelector => {
                    left.extend(hint_pair("[1-4]", "Choose", Color::Yellow));
                    left.extend(hint_pair("[↑/↓]", "Move", Color::DarkGray));
                    left.extend(hint_pair("[Enter]", "Apply", Color::Yellow));
                    left.extend(hint_pair("[Esc]", "Close", Color::DarkGray));
                }
                HubOverlay::None => {
                    if app.active_transfer_id.is_some() || app.is_starting_transfer {
                        let is_paused = app
                            .active_progress
                            .as_ref()
                            .is_some_and(|p| p.status == TransferStatus::Paused);
                        left.extend(hint_pair(
                            "[P]",
                            if is_paused { "Resume" } else { "Pause" },
                            Color::DarkGray,
                        ));
                        left.extend(hint_pair("[C]", "Cancel", Color::LightRed));
                        left.extend(hint_pair("[D]", "Engine details", Color::DarkGray));
                    } else if app.completed_verdict.is_some() {
                        left.extend(hint_pair("[B]", "Breakdown", Color::DarkGray));
                        left.extend(hint_pair("[Enter/Esc]", "Done", Color::Yellow));
                        left.extend(hint_pair("[F]", "Send more", Color::DarkGray));
                    } else if !app.send_queue.is_empty() {
                        left.extend(hint_pair("[S/Enter]", "Send", Color::Yellow));
                        left.extend(hint_pair("[F]", "Add files", Color::DarkGray));
                        left.extend(hint_pair("[X]", "Remove", Color::DarkGray));
                        left.extend(hint_pair("[C]", "Clear", Color::LightRed));
                        left.extend(hint_pair("[P]", "Peer", Color::DarkGray));
                        left.extend(hint_pair("[T]", "Transport", Color::DarkGray));
                        if app.hotspot_available && !app.hotspot_connected {
                            left.extend(hint_pair("[H]", "Hotspot", Color::Yellow));
                        }
                        left.extend(hint_pair(
                            "[R]",
                            if app.receive_armed { "Stop Rx" } else { "Listen" },
                            Color::DarkGray,
                        ));
                    } else if app.receive_armed && !app.hub_show_send_while_armed {
                        left.extend(hint_pair("[F]", "Send files", Color::DarkGray));
                        left.extend(hint_pair("[R]", "Stop listening", Color::LightRed));
                        if app.hotspot_available && !app.hotspot_connected {
                            left.extend(hint_pair("[H]", "Hotspot", Color::Yellow));
                        }
                        left.extend(hint_pair("[Q]", "Quit", Color::DarkGray));
                    } else {
                        left.extend(hint_pair("[F]", "Browse files", Color::Yellow));
                        left.extend(hint_pair("[R]", "Listen", Color::DarkGray));
                        left.extend(hint_pair("[P]", "Peer", Color::DarkGray));
                        left.extend(hint_pair("[T]", "Transport", Color::DarkGray));
                        if app.hotspot_available && !app.hotspot_connected {
                            left.extend(hint_pair("[H]", "Hotspot", Color::Yellow));
                        }
                        left.extend(hint_pair("[Q]", "Quit", Color::DarkGray));
                    }
                }
            },
            Screen::FileBrowser => {
                left.extend(hint_pair("[Space]", "Toggle", Color::Yellow));
                left.extend(hint_pair("[Enter]", "Open/Add", Color::DarkGray));
                left.extend(hint_pair("[Backspace]", "Up", Color::DarkGray));
                left.extend(hint_pair("[Tab/S]", "Done", Color::Yellow));
                left.extend(hint_pair("[Esc]", "Back", Color::DarkGray));
            }
            Screen::Activity => {
                if let Some(ref insp) = app.activity_inspector {
                    left.extend(hint_pair(
                        "[L]",
                        if insp.show_logs { "Breakdown" } else { "Engine logs" },
                        Color::Yellow,
                    ));
                    left.extend(hint_pair("[↑/↓]", "Scroll", Color::DarkGray));
                    if matches!(
                        insp.summary.status,
                        TransferStatus::Paused | TransferStatus::Failed
                    ) {
                        left.extend(hint_pair("[Enter]", "Resume", Color::Yellow));
                    }
                    left.extend(hint_pair("[Esc]", "Close", Color::DarkGray));
                } else {
                    left.extend(hint_pair("[Tab]", "Filter", Color::DarkGray));
                    left.extend(hint_pair("[↑/↓]", "Select", Color::DarkGray));
                    left.extend(hint_pair("[Enter]", "Resume", Color::Yellow));
                    left.extend(hint_pair("[B/D]", "Breakdown", Color::DarkGray));
                    left.extend(hint_pair("[R]", "Refresh", Color::DarkGray));
                }
            }
            Screen::Tune => {
                if app.is_calibrating {
                    left.extend(hint_pair("[X]", "Cancel calibration", Color::LightRed));
                } else {
                    left.extend(hint_pair("[C]", "Calibrate", Color::Yellow));
                    left.extend(hint_pair("[B]", "Speed test", Color::DarkGray));
                    left.extend(hint_pair("[M]", "Size", Color::DarkGray));
                    left.extend(hint_pair("[P]", "Peer IP", Color::DarkGray));
                    if app.saved_calibration.is_some() {
                        left.extend(hint_pair("[Del]", "Reset", Color::LightRed));
                    }
                    if app.calibration_result.is_some() || app.benchmark_result.is_some() {
                        left.extend(hint_pair("[Esc]", "Clear", Color::DarkGray));
                    }
                }
            }
            Screen::Settings => {
                left.extend(hint_pair("[↑/↓]", "Select", Color::DarkGray));
                left.extend(hint_pair("[Enter]", "Edit / Cycle", Color::Yellow));
                left.extend(hint_pair("[Esc]", "Hub", Color::DarkGray));
                left.extend(hint_pair("[Q]", "Quit", Color::DarkGray));
            }
        }
    }

    let mut bottom_spans = left;
    if let Some(ref msg) = app.status_message {
        let trimmed = msg.trim();
        if !trimmed.is_empty() {
            let left_len: usize = bottom_spans.iter().map(|s| s.content.chars().count()).sum();
            let msg_display = format!("{} ", trimmed);
            let msg_len = msg_display.chars().count();
            let avail = area.width as usize;
            if avail > left_len + msg_len + 2 {
                bottom_spans.push(Span::raw(" ".repeat(avail - left_len - msg_len)));
                let color = if trimmed.starts_with("Failed") || trimmed.contains("error") {
                    Color::LightRed
                } else if trimmed.contains("Verified") || trimmed.contains("Connected") {
                    Color::Green
                } else {
                    Color::Gray
                };
                bottom_spans.push(Span::styled(msg_display, Style::default().fg(color)));
            }
        }
    }

    let lines = vec![
        Line::from(Span::styled(
            hairline(area.width as usize),
            Style::default().fg(Color::DarkGray),
        )),
        Line::from(bottom_spans),
    ];

    f.render_widget(Paragraph::new(lines), area);
}

fn hint_pair(key: &'static str, label: &'static str, key_color: Color) -> Vec<Span<'static>> {
    vec![
        Span::styled(
            key,
            Style::default().fg(key_color).add_modifier(Modifier::BOLD),
        ),
        Span::styled(format!(" {}   ", label), Style::default().fg(Color::Gray)),
    ]
}

pub fn hairline(width: usize) -> String {
    "─".repeat(width)
}

pub fn format_bytes(size: u64) -> String {
    if size >= 1024 * 1024 * 1024 {
        format!("{:.2} GB", size as f64 / (1024.0 * 1024.0 * 1024.0))
    } else if size >= 1024 * 1024 {
        format!("{:.1} MB", size as f64 / (1024.0 * 1024.0))
    } else if size >= 1024 {
        format!("{:.1} KB", size as f64 / 1024.0)
    } else {
        format!("{} B", size)
    }
}

pub fn format_eta(seconds: Option<u64>) -> String {
    match seconds {
        None => "--".to_string(),
        Some(s) if s < 60 => format!("{}s", s),
        Some(s) if s < 3600 => format!("{}m {}s", s / 60, s % 60),
        Some(s) => format!("{}h {}m", s / 3600, (s % 3600) / 60),
    }
}

/// Returns true when tall 4-row half-block numerals fit cleanly without clipping.
pub fn should_use_block_numerals(viewport_height: u16, viewport_width: u16) -> bool {
    viewport_height >= 28 && viewport_width >= 48
}

/// Renders a speed string (`"81.2"` or `"--.-"`) into 4 rows of crisp half-block (`▀▄█`) ASCII numerals.
pub fn render_block_numeral_lines(text: &str) -> [String; 4] {
    let mut rows = [String::new(), String::new(), String::new(), String::new()];
    let mut first = true;

    for ch in text.chars() {
        let glyph = match ch {
            '0' => ["█▀▀▀█", "█   █", "█   █", "█▄▄▄█"],
            '1' => [" ▀█  ", "  █  ", "  █  ", "▄▄█▄▄"],
            '2' => ["▀▀▀▀█", "▄▄▄▄█", "█    ", "█▄▄▄▄"],
            '3' => ["▀▀▀▀█", "▄▄▄▄█", "    █", "▄▄▄▄█"],
            '4' => ["█   █", "█▄▄▄█", "    █", "    █"],
            '5' => ["█▀▀▀▀", "█▄▄▄▄", "    █", "▄▄▄▄█"],
            '6' => ["█▀▀▀▀", "█▄▄▄▄", "█   █", "█▄▄▄█"],
            '7' => ["▀▀▀▀█", "    █", "    █", "    █"],
            '8' => ["█▀▀▀█", "█▄▄▄█", "█   █", "█▄▄▄█"],
            '9' => ["█▀▀▀█", "█▄▄▄█", "    █", "▄▄▄▄█"],
            '.' => ["  ", "  ", "  ", "▄▄"],
            '-' => ["    ", "▄▄▄▄", "    ", "    "],
            _ => ["  ", "  ", "  ", "  "],
        };
        if !first {
            for r in &mut rows {
                r.push(' ');
            }
        }
        first = false;
        for (idx, part) in glyph.iter().enumerate() {
            rows[idx].push_str(part);
        }
    }

    rows
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SplitBarSegments {
    pub dominant_cols: usize,
    pub secondary_cols: usize,
    pub unfilled_cols: usize,
    pub dominant_is_wifi: bool,
    pub wifi_pct: u16,
    pub usb_pct: u16,
}

/// Computes single-bar proportional lane split (`█` dominant, `▓` secondary, `░` unfilled).
/// Automatically collapses to solid `█` when only one link is active or on failover.
pub fn compute_split_bar(
    width: usize,
    percent: f64,
    usb_mbps: f64,
    wifi_mbps: f64,
    usb_bytes: u64,
    wifi_bytes: u64,
) -> SplitBarSegments {
    let total_width = width.max(1);
    let clamped_pct = percent.clamp(0.0, 100.0);
    let total_filled = ((clamped_pct / 100.0) * total_width as f64)
        .round()
        .clamp(0.0, total_width as f64) as usize;
    let unfilled_cols = total_width.saturating_sub(total_filled);

    let (u, w) = if usb_mbps > 0.01 || wifi_mbps > 0.01 {
        (usb_mbps.max(0.0), wifi_mbps.max(0.0))
    } else {
        (usb_bytes as f64, wifi_bytes as f64)
    };

    let sum = u + w;
    let (wifi_pct, usb_pct, dominant_is_wifi, dominant_cols, secondary_cols) = if sum <= 0.0 {
        (50, 50, true, total_filled, 0)
    } else {
        let w_pct = ((w / sum) * 100.0).round().clamp(0.0, 100.0) as u16;
        let u_pct = 100u16.saturating_sub(w_pct);
        let dom_wifi = w >= u;
        let sec_val = w.min(u);
        if sec_val / sum < 0.02 {
            (w_pct, u_pct, dom_wifi, total_filled, 0)
        } else {
            let sec_cols = ((sec_val / sum) * total_filled as f64).round() as usize;
            let sec_cols = sec_cols.min(total_filled);
            let dom_cols = total_filled.saturating_sub(sec_cols);
            (w_pct, u_pct, dom_wifi, dom_cols, sec_cols)
        }
    };

    SplitBarSegments {
        dominant_cols,
        secondary_cols,
        unfilled_cols,
        dominant_is_wifi,
        wifi_pct,
        usb_pct,
    }
}

pub fn render_split_bar_line(segs: &SplitBarSegments) -> Line<'static> {
    let mut spans = vec![Span::raw("  ")];
    if segs.dominant_cols > 0 {
        spans.push(Span::styled(
            "█".repeat(segs.dominant_cols),
            Style::default().fg(Color::Yellow),
        ));
    }
    if segs.secondary_cols > 0 {
        spans.push(Span::styled(
            "▓".repeat(segs.secondary_cols),
            Style::default().fg(Color::Gray),
        ));
    }
    if segs.unfilled_cols > 0 {
        spans.push(Span::styled(
            "░".repeat(segs.unfilled_cols),
            Style::default().fg(Color::DarkGray),
        ));
    }
    Line::from(spans)
}

/// Returns true if USB dropped mid-transfer while Wi-Fi continues carrying traffic.
pub fn is_usb_failover(progress: &TransferProgress, usb_peer_connected: bool) -> bool {
    let usb_mbps = progress.usb_throughput_bps / (1024.0 * 1024.0);
    let wifi_mbps = progress.wifi_throughput_bps / (1024.0 * 1024.0);
    let had_usb_drop = progress.usb_errors > 0
        || (usb_peer_connected
            && progress.usb_bytes_transferred > 0
            && progress.wifi_bytes_transferred > 0);
    had_usb_drop && usb_mbps < 0.05 && (wifi_mbps > 0.1 || progress.usb_errors > 0)
}

/// Returns true if Wi-Fi dropped mid-transfer while USB continues carrying traffic.
pub fn is_wifi_failover(progress: &TransferProgress) -> bool {
    let usb_mbps = progress.usb_throughput_bps / (1024.0 * 1024.0);
    let wifi_mbps = progress.wifi_throughput_bps / (1024.0 * 1024.0);
    progress.wifi_errors > 0 && wifi_mbps < 0.05 && usb_mbps > 0.1
}

/// Renders normalized 4-stage pipeline bars (`Read · Verify · Links · Write`).
pub fn render_pipeline_breakdown_lines(
    insight: &BottleneckInsightUi,
    bar_width: usize,
) -> Vec<Line<'static>> {
    let mut lines = Vec::new();
    let width = bar_width.clamp(12, 42);

    for stage in &insight.stages {
        let filled = ((stage.fraction as f64) * width as f64)
            .round()
            .clamp(1.0, width as f64) as usize;
        let unfilled = width.saturating_sub(filled);

        let (label_style, bar_color) = if stage.is_bottleneck {
            (
                Style::default()
                    .fg(Color::LightRed)
                    .add_modifier(Modifier::BOLD),
                Color::LightRed,
            )
        } else {
            (Style::default().fg(Color::Gray), Color::Green)
        };

        let speed_text = if stage.speed_mbps > 0.05 {
            format!("{:>6.1} MB/s", stage.speed_mbps)
        } else {
            "         —".to_string()
        };
        let suffix = if stage.is_bottleneck {
            "  Bottleneck"
        } else {
            ""
        };

        lines.push(Line::from(vec![
            Span::styled(format!("  {:<8} ", stage.label), label_style),
            Span::styled("█".repeat(filled), Style::default().fg(bar_color)),
            Span::styled("░".repeat(unfilled), Style::default().fg(Color::DarkGray)),
            Span::styled(format!("  {}", speed_text), label_style),
            Span::styled(
                suffix.to_string(),
                Style::default()
                    .fg(Color::LightRed)
                    .add_modifier(Modifier::BOLD),
            ),
        ]));
    }

    lines
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::backend::TestBackend;
    use ratatui::Terminal;
    use turbotransfer_core::manifest::{TransferRole, TransferStatus};
    use turbotransfer_core::transfer::TransferSummary;
    use uuid::Uuid;

    fn buffer_text(terminal: &Terminal<TestBackend>) -> String {
        let buf = terminal.backend().buffer();
        let mut out = String::new();
        for y in 0..buf.area.height {
            for x in 0..buf.area.width {
                out.push_str(buf[(x, y)].symbol());
            }
            out.push('\n');
        }
        out
    }

    fn make_progress(bytes: u64, total: u64, usb_mbps: f64, wifi_mbps: f64) -> TransferProgress {
        let agg_mbps = usb_mbps + wifi_mbps;
        TransferProgress {
            transfer_id: Uuid::new_v4(),
            file_name: "movie.mkv".to_string(),
            file_size: total,
            bytes_transferred: bytes,
            percent: if total > 0 {
                (bytes as f64 / total as f64) * 100.0
            } else {
                0.0
            },
            usb_throughput_bps: usb_mbps * 1024.0 * 1024.0,
            wifi_throughput_bps: wifi_mbps * 1024.0 * 1024.0,
            aggregate_throughput_bps: agg_mbps * 1024.0 * 1024.0,
            eta_seconds: Some(12),
            duration_seconds: 4.0,
            usb_bytes_transferred: bytes / 4,
            wifi_bytes_transferred: (bytes * 3) / 4,
            total_chunks: 100,
            completed_chunks: 50,
            retry_count: 0,
            usb_errors: 0,
            wifi_errors: 0,
            status: TransferStatus::InProgress,
            peer_name: None,
        }
    }

    #[test]
    fn test_adaptive_block_numerals_tall_vs_compact_and_handshaking() {
        let mut app = AppState::new();
        app.active_transfer_id = Some(Uuid::new_v4());
        app.active_progress = Some(make_progress(500 * 1024 * 1024, 1000 * 1024 * 1024, 12.0, 69.2));

        // Tall viewport (>= 28 rows): renders 4-row half-block numerals
        let mut tall = Terminal::new(TestBackend::new(100, 30)).unwrap();
        tall.draw(|f| render_ui(f, &app)).unwrap();
        let tall_text = buffer_text(&tall);
        assert!(tall_text.contains('▀'));
        assert!(tall_text.contains('▄'));
        assert!(tall_text.contains("MB/s"));

        // Compact viewport (< 28 rows): collapses cleanly to single-line tabular numerals
        let mut compact = Terminal::new(TestBackend::new(100, 24)).unwrap();
        compact.draw(|f| render_ui(f, &app)).unwrap();
        let compact_text = buffer_text(&compact);
        assert!(!compact_text.contains("█▀▀▀█"));
        assert!(compact_text.contains("81.2 MB/s"));

        // Handshaking state when bytes_transferred == 0
        app.active_progress = Some(make_progress(0, 1000 * 1024 * 1024, 0.0, 0.0));
        compact.draw(|f| render_ui(f, &app)).unwrap();
        let handshake_text = buffer_text(&compact);
        assert!(handshake_text.contains("Handshaking"));
        assert!(handshake_text.contains("--.- MB/s"));
    }

    #[test]
    fn test_proportional_split_bar_math_and_failover_rendering() {
        // Dual active links: 75% Wi-Fi (dominant), 25% USB (secondary) at 60% overall
        let dual = compute_split_bar(50, 60.0, 20.0, 60.0, 200, 600);
        assert_eq!(dual.dominant_cols + dual.secondary_cols + dual.unfilled_cols, 50);
        assert_eq!(dual.dominant_cols + dual.secondary_cols, 30);
        assert!(dual.dominant_is_wifi);
        assert!(dual.dominant_cols > dual.secondary_cols);
        assert!(dual.secondary_cols > 0);

        // Failover: USB dropped (0 MB/s, errors > 0), collapses to solid dominant bar
        let failover_seg = compute_split_bar(50, 60.0, 0.0, 60.0, 100, 500);
        assert_eq!(failover_seg.secondary_cols, 0);
        assert_eq!(failover_seg.dominant_cols, 30);

        let mut app = AppState::new();
        app.active_transfer_id = Some(Uuid::new_v4());
        app.usb_connected = true;
        let mut prog = make_progress(500, 1000, 0.0, 52.0);
        prog.usb_errors = 1;
        app.active_progress = Some(prog);

        let mut term = Terminal::new(TestBackend::new(100, 30)).unwrap();
        term.draw(|f| render_ui(f, &app)).unwrap();
        let text = buffer_text(&term);
        assert!(text.contains("[!] USB disconnected"));
        assert!(text.contains('█'));
        assert!(text.contains('░'));
    }

    #[test]
    fn test_persistent_listening_badge_across_all_four_tabs() {
        let mut app = AppState::new();
        app.receive_armed = true;
        app.cached_transfers = vec![TransferSummary {
            transfer_id: Uuid::new_v4(),
            file_name: "sample.zip".to_string(),
            file_size: 4096,
            status: TransferStatus::Completed,
            role: TransferRole::Receiver,
            peer_name: None,
        }];

        let mut term = Terminal::new(TestBackend::new(100, 30)).unwrap();
        for screen in [Screen::Hub, Screen::Activity, Screen::Tune, Screen::Settings] {
            app.current_screen = screen;
            term.draw(|f| render_ui(f, &app)).unwrap();
            let text = buffer_text(&term);
            assert!(
                text.contains("Listening"),
                "Expected Listening indicator on screen {:?}",
                screen
            );
            assert!(text.contains("[1] Hub"));
            assert!(text.contains("[2] Activity"));
            assert!(text.contains("[3] Tune"));
            assert!(text.contains("[4] Settings"));
        }
    }

    #[test]
    fn test_verdict_activity_inspector_and_tune_rendering() {
        use std::collections::HashMap;
        use turbotransfer_core::benchmark::BenchmarkResult;
        use turbotransfer_core::util::telemetry::{BottleneckReport, ChannelMetric};

        let mut app = AppState::new();
        let tid = Uuid::new_v4();
        let report = BottleneckReport {
            transfer_id: tid.to_string(),
            file_name: "build.iso".to_string(),
            file_size: 512 * 1024 * 1024,
            role: "Sender".to_string(),
            total_duration_ms: 6000,
            avg_throughput_mbps: 85.3,
            peak_throughput_mbps: 94.1,
            sender_disk_read_mbps: 420.0,
            sender_disk_read_avg_us: 800.0,
            sender_disk_read_p95_us: 1200.0,
            sender_checksum_mbps: 1100.0,
            sender_checksum_avg_us: 300.0,
            receiver_disk_write_mbps: 0.0,
            receiver_disk_write_avg_us: 0.0,
            receiver_disk_write_p95_us: 0.0,
            receiver_max_queue_depth: 0,
            receiver_finalize_ms: 8,
            channels: vec![ChannelMetric {
                channel_name: "Wi-Fi".to_string(),
                bytes_transferred: 400 * 1024 * 1024,
                chunks_transferred: 200,
                throughput_mbps: 70.0,
                max_in_flight: 24,
                avg_socket_write_us: 500.0,
                avg_rtt_ms: 4.2,
                p95_rtt_ms: 8.9,
                nack_count: 0,
                disconnect_count: 0,
            }],
            stage_durations_pct: HashMap::new(),
            primary_bottleneck: "BALANCED_WIRE_SPEED".to_string(),
            recommendations: vec!["Wire speed achieved".to_string()],
        };

        // 1. Hub Verdict Complete + 4-stage pipeline drawer
        app.completed_verdict = Some(crate::app::CompletedVerdict {
            transfer_id: tid,
            file_name: "build.iso".to_string(),
            total_bytes: 512 * 1024 * 1024,
            file_count: 1,
            duration_secs: 6.0,
            avg_mbps: 85.3,
            peak_mbps: 94.1,
            usb_mbps: 15.3,
            wifi_mbps: 70.0,
            usb_bytes: 112 * 1024 * 1024,
            wifi_bytes: 400 * 1024 * 1024,
            peer_name: "OnePlus 13".to_string(),
            is_outgoing: true,
            report: Some(report.clone()),
        });
        app.show_verdict_breakdown = true;

        let mut term = Terminal::new(TestBackend::new(100, 32)).unwrap();
        term.draw(|f| render_ui(f, &app)).unwrap();
        let verdict_txt = buffer_text(&term);
        assert!(verdict_txt.contains("Verified"));
        assert!(verdict_txt.contains("Sent to OnePlus 13"));
        assert!(verdict_txt.contains("Peak 94.1 MB/s"));
        assert!(verdict_txt.contains("Both links ran cleanly at full speed"));
        assert!(verdict_txt.contains("Read"));
        assert!(verdict_txt.contains("Verify"));
        assert!(verdict_txt.contains("Links"));
        assert!(verdict_txt.contains("Write"));

        // 2. Activity Breakdown & Logs drawer
        app.current_screen = Screen::Activity;
        app.activity_inspector = Some(crate::app::ActivityInspector {
            summary: TransferSummary {
                transfer_id: tid,
                file_name: "build.iso".to_string(),
                file_size: 512 * 1024 * 1024,
                status: TransferStatus::Completed,
                role: TransferRole::Sender,
                peer_name: None,
            },
            report: Some(report),
            log_lines: vec!["   12ms | INFO | FINALIZE | Session | Transfer completed".to_string()],
            log_scroll: 0,
            show_logs: false,
            loading: false,
        });
        term.draw(|f| render_ui(f, &app)).unwrap();
        let insp_txt = buffer_text(&term);
        assert!(insp_txt.contains("4-Stage Pipeline"));
        assert!(insp_txt.contains("RTT avg 4.2ms"));

        app.activity_inspector.as_mut().unwrap().show_logs = true;
        term.draw(|f| render_ui(f, &app)).unwrap();
        let logs_txt = buffer_text(&term);
        assert!(logs_txt.contains("Transfer completed"));

        // 3. Tune Speed Test result rendering
        app.current_screen = Screen::Tune;
        let bench: BenchmarkResult = serde_json::from_value(serde_json::json!({
            "target_device_id": Uuid::new_v4(),
            "transport": "Combined",
            "throughput_mbps": 78.5,
            "avg_speed_mbps": 78.5,
            "peak_speed_mbps": 88.2,
            "usb_avg_mbps": 14.2,
            "wifi_avg_mbps": 64.3,
            "duration_ms": 3180,
            "bytes_transferred": 250 * 1024 * 1024,
            "timestamp": "2026-12-02T00:00:00Z"
        }))
        .unwrap();
        app.benchmark_result = Some(bench);
        term.draw(|f| render_ui(f, &app)).unwrap();
        let tune_txt = buffer_text(&term);
        assert!(tune_txt.contains("Avg Speed: 78.5 MB/s"));
        assert!(tune_txt.contains("Peak Speed: 88.2 MB/s"));
        assert!(tune_txt.contains("Duration: 3.18s"));
        assert!(tune_txt.contains("USB 14.2 MB/s"));
        assert!(tune_txt.contains("5 GHz 64.3 MB/s"));
    }
}

