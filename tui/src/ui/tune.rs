use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use ratatui::Frame;
use turbotransfer_core::benchmark::WindowPreset;

use crate::app::{AppState, InputTarget};
use crate::ui::hairline;

pub fn render_tune(f: &mut Frame, app: &AppState, area: Rect) {
    let peer = app.active_peer_name();
    let is_editing_addr = app.input_target == InputTarget::TunePeerAddress;

    let mut lines = vec![Line::from("")];

    // Peer & Target Address line
    if is_editing_addr {
        lines.push(Line::from(vec![
            Span::styled("  Target peer   ", Style::default().fg(Color::Gray)),
            Span::styled(
                format!("{}_", app.edit_buffer),
                Style::default()
                    .fg(Color::Yellow)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                "   ([Enter] Save · [Esc] Cancel)",
                Style::default().fg(Color::DarkGray),
            ),
        ]));
    } else {
        let addr_display = if app.peer_address_input.trim().is_empty() {
            "Auto-detect (USB / 5 GHz)".to_string()
        } else {
            app.peer_address_input.trim().to_string()
        };
        lines.push(Line::from(vec![
            Span::styled("  Peer          ", Style::default().fg(Color::DarkGray)),
            Span::styled(
                peer.clone(),
                Style::default()
                    .fg(Color::White)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled("   ·   ", Style::default().fg(Color::DarkGray)),
            Span::styled(addr_display, Style::default().fg(Color::Gray)),
            Span::styled("   [P] Edit IP:Port", Style::default().fg(Color::DarkGray)),
        ]));
    }

    lines.push(Line::from(Span::styled(
        format!("  {}", hairline(area.width.saturating_sub(4) as usize)),
        Style::default().fg(Color::DarkGray),
    )));
    lines.push(Line::from(""));

    // 1. Saved Link Profile block
    if let Some(ref saved) = app.saved_calibration {
        let chunk_str = saved
            .config
            .chunk_size_bytes
            .map(|b| {
                let mib = b as f64 / (1024.0 * 1024.0);
                if mib >= 1.0 {
                    format!("{:.0} MiB", mib)
                } else {
                    format!("{} KiB", b / 1024)
                }
            })
            .unwrap_or_else(|| "Auto".to_string());
        let streams_str = saved
            .config
            .wifi_stream_count
            .map(|n| format!("{} streams", n))
            .unwrap_or_else(|| "Auto".to_string());
        let window_str = match saved.config.wifi_window_preset {
            Some(WindowPreset::Conservative) => "Conservative",
            Some(WindowPreset::Balanced) => "Balanced",
            Some(WindowPreset::Aggressive) => "Aggressive",
            Some(WindowPreset::Max) => "Max",
            None => "Auto",
        };

        lines.push(Line::from(vec![
            Span::styled(
                format!("  Tuned for {}", peer),
                Style::default()
                    .fg(Color::Green)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled("   [Del] Clear", Style::default().fg(Color::LightRed)),
        ]));
        lines.push(Line::from(vec![
            Span::styled(
                format!("  {:.1} MB/s", saved.expected_speed_mbps),
                Style::default()
                    .fg(Color::White)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!(
                    " expected   ·   {}   ·   Chunk {}   ·   Window {}",
                    streams_str, chunk_str, window_str
                ),
                Style::default().fg(Color::Gray),
            ),
        ]));
    } else {
        lines.push(Line::from(Span::styled(
            format!("  Not tuned yet for {}", peer),
            Style::default()
                .fg(Color::White)
                .add_modifier(Modifier::BOLD),
        )));
        lines.push(Line::from(Span::styled(
            "  Run 10-step calibration once to discover optimal Wi-Fi lanes, chunk size, and window.",
            Style::default().fg(Color::DarkGray),
        )));
    }

    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled(
        format!("  {}", hairline(area.width.saturating_sub(4) as usize)),
        Style::default().fg(Color::DarkGray),
    )));
    lines.push(Line::from(""));

    // 2. Link Calibration block
    lines.push(Line::from(Span::styled(
        "  Link Calibration",
        Style::default()
            .fg(Color::White)
            .add_modifier(Modifier::BOLD),
    )));

    if app.is_calibrating {
        let step = app
            .calibration_progress
            .as_ref()
            .map(|p| p.current_step)
            .unwrap_or(1);
        let total = app
            .calibration_progress
            .as_ref()
            .map(|p| p.total_steps)
            .unwrap_or(10)
            .max(1);
        let stage = app
            .calibration_progress
            .as_ref()
            .map(|p| p.stage.as_str())
            .unwrap_or("preparing");
        let last_speed = app
            .calibration_progress
            .as_ref()
            .and_then(|p| p.last_result_mbps)
            .map(|v| format!(" · Last {:.1} MB/s", v))
            .unwrap_or_default();

        let pct = (step as f64 / total as f64).clamp(0.0, 1.0);
        let bar_w = (area.width.saturating_sub(28) as usize).clamp(16, 44);
        let filled = ((pct * bar_w as f64).round() as usize).min(bar_w);
        let unfilled = bar_w.saturating_sub(filled);

        lines.push(Line::from(vec![
            Span::styled(
                format!("  Step {}/{} ({})", step, total, stage),
                Style::default()
                    .fg(Color::Yellow)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(last_speed, Style::default().fg(Color::Green)),
        ]));
        lines.push(Line::from(vec![
            Span::raw("  "),
            Span::styled("█".repeat(filled), Style::default().fg(Color::Yellow)),
            Span::styled("░".repeat(unfilled), Style::default().fg(Color::DarkGray)),
            Span::styled(
                format!("  {:.0}%", pct * 100.0),
                Style::default()
                    .fg(Color::White)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                "   [X] Cancel",
                Style::default()
                    .fg(Color::LightRed)
                    .add_modifier(Modifier::BOLD),
            ),
        ]));
    } else if let Some(ref cal) = app.calibration_result {
        lines.push(Line::from(vec![
            Span::styled(
                "  ✓ Calibration winner: ",
                Style::default()
                    .fg(Color::Green)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!("{:.1} MB/s", cal.best_speed_mbps),
                Style::default()
                    .fg(Color::White)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!(
                    " in {:.1}s  ({} streams, {:.1} MiB, {:?})",
                    cal.total_duration_ms as f64 / 1000.0,
                    cal.best_config.wifi_stream_count.unwrap_or(3),
                    cal.best_config
                        .chunk_size_bytes
                        .unwrap_or(2 * 1024 * 1024) as f64
                        / (1024.0 * 1024.0),
                    cal.best_config.wifi_window_preset.unwrap_or_default()
                ),
                Style::default().fg(Color::Gray),
            ),
        ]));
        for c in cal.all_candidates.iter().take(6) {
            lines.push(Line::from(Span::styled(
                format!(
                    "    {:<13}  {:>6.1} MB/s  ({:.1}s)  [streams={}, chunk={}K]",
                    c.sweep_stage,
                    c.avg_speed_mbps,
                    c.duration_ms as f64 / 1000.0,
                    c.config.wifi_stream_count.unwrap_or(3),
                    c.config.chunk_size_bytes.unwrap_or(2 * 1024 * 1024) / 1024
                ),
                Style::default().fg(Color::DarkGray),
            )));
        }
    } else {
        lines.push(Line::from(vec![
            Span::styled(
                "  [C] ",
                Style::default()
                    .fg(Color::Yellow)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!("Calibrate {} (10-step adaptive sweep)", peer),
                Style::default().fg(Color::Gray),
            ),
        ]));
    }

    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled(
        format!("  {}", hairline(area.width.saturating_sub(4) as usize)),
        Style::default().fg(Color::DarkGray),
    )));
    lines.push(Line::from(""));

    // 3. Ephemeral Speed Test block
    lines.push(Line::from(vec![
        Span::styled(
            "  Speed Test",
            Style::default()
                .fg(Color::White)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            format!("   {} MB ephemeral (Combined USB + 5 GHz)", app.benchmark_size_mb),
            Style::default().fg(Color::Gray),
        ),
        Span::styled("   [M] Cycle size", Style::default().fg(Color::DarkGray)),
    ]));

    if app.is_benchmarking {
        lines.push(Line::from(Span::styled(
            format!("  Running {} MB speed test…", app.benchmark_size_mb),
            Style::default()
                .fg(Color::Yellow)
                .add_modifier(Modifier::BOLD),
        )));
    } else if let Some(ref res) = app.benchmark_result {
        lines.push(Line::from(vec![
            Span::styled("  Avg Speed: ", Style::default().fg(Color::Gray)),
            Span::styled(
                format!("{:.1} MB/s", res.avg_speed_mbps),
                Style::default()
                    .fg(Color::White)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled("   Peak Speed: ", Style::default().fg(Color::Gray)),
            Span::styled(
                format!("{:.1} MB/s", res.peak_speed_mbps),
                Style::default()
                    .fg(Color::Green)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled("   Duration: ", Style::default().fg(Color::Gray)),
            Span::styled(
                format!("{:.2}s", res.duration_ms as f64 / 1000.0),
                Style::default().fg(Color::White),
            ),
        ]));
        lines.push(Line::from(Span::styled(
            format!(
                "  Split: USB {:.1} MB/s  ·  5 GHz {:.1} MB/s   ([Esc] Clear · [B] Run again)",
                res.usb_avg_mbps, res.wifi_avg_mbps
            ),
            Style::default().fg(Color::Gray),
        )));
    } else {
        lines.push(Line::from(vec![
            Span::styled(
                "  [B] ",
                Style::default()
                    .fg(Color::Yellow)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                "Run ephemeral speed test",
                Style::default().fg(Color::Gray),
            ),
        ]));
    }

    f.render_widget(Paragraph::new(lines), area);
}
