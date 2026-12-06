use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use ratatui::Frame;
use turbotransfer_core::manifest::TransferStatus;

use crate::app::{AppState, HubOverlay, TRANSPORT_MODES};
use crate::telemetry::summarize_bottleneck;
use crate::ui::{
    compute_split_bar, format_bytes, format_eta, hairline, is_usb_failover, is_wifi_failover,
    render_block_numeral_lines, render_pipeline_breakdown_lines, render_split_bar_line,
    should_use_block_numerals,
};

pub fn render_hub(f: &mut Frame, app: &AppState, area: Rect, full_area: Rect) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(2), // Topology + Hotspot strip
            Constraint::Min(8),    // Morphing primary workspace
        ])
        .split(area);

    render_topology_strip(f, app, chunks[0]);

    match app.hub_overlay {
        HubOverlay::PeerSelector => render_peer_selector(f, app, chunks[1]),
        HubOverlay::TransportSelector => render_transport_selector(f, app, chunks[1]),
        HubOverlay::None => {
            if app.active_transfer_id.is_some() || app.is_starting_transfer {
                render_active_transfer(f, app, chunks[1], full_area);
            } else if let Some(ref verdict) = app.completed_verdict {
                render_verdict(f, app, verdict, chunks[1]);
            } else if app.receive_armed
                && !app.hub_show_send_while_armed
                && app.send_queue.is_empty()
            {
                render_receive_listening(f, app, chunks[1]);
            } else if !app.send_queue.is_empty() {
                render_queued_send(f, app, chunks[1]);
            } else {
                render_idle_ready(f, app, chunks[1]);
            }
        }
    }
}

fn render_topology_strip(f: &mut Frame, app: &AppState, area: Rect) {
    let mut left_spans = vec![Span::raw("  ")];
    if app.has_peer() {
        let peer = app.active_peer_name();
        left_spans.push(Span::styled("Linked to ", Style::default().fg(Color::Gray)));
        left_spans.push(Span::styled(
            peer.clone(),
            Style::default()
                .fg(Color::White)
                .add_modifier(Modifier::BOLD),
        ));
        left_spans.push(Span::styled(
            format!(" · {}", app.active_peer_transport_summary()),
            Style::default().fg(Color::Gray),
        ));
        if app.saved_calibration.is_some() {
            left_spans.push(Span::styled(
                format!("  ·  Tuned for {}", peer),
                Style::default()
                    .fg(Color::Green)
                    .add_modifier(Modifier::BOLD),
            ));
        }
    } else {
        left_spans.push(Span::styled(
            "Looking for a device",
            Style::default().fg(Color::DarkGray),
        ));
        left_spans.push(Span::styled(
            format!(" · {}", app.selected_transport_label()),
            Style::default().fg(Color::Gray),
        ));
    }

    let right_span = if app.is_connecting_hotspot {
        Some(Span::styled(
            "Connecting 5 GHz hotspot…  ",
            Style::default()
                .fg(Color::Yellow)
                .add_modifier(Modifier::BOLD),
        ))
    } else if app.hotspot_connected {
        Some(Span::styled(
            "5 GHz Hotspot Connected  ",
            Style::default()
                .fg(Color::Green)
                .add_modifier(Modifier::BOLD),
        ))
    } else if app.hotspot_available {
        Some(Span::styled(
            "[H] Connect Hotspot  ",
            Style::default()
                .fg(Color::Yellow)
                .add_modifier(Modifier::BOLD),
        ))
    } else {
        None
    };

    let mut row_spans = left_spans;
    if let Some(rs) = right_span {
        let left_len: usize = row_spans.iter().map(|s| s.content.chars().count()).sum();
        let right_len = rs.content.chars().count();
        let avail = area.width as usize;
        if avail > left_len + right_len + 2 {
            row_spans.push(Span::raw(" ".repeat(avail - left_len - right_len)));
            row_spans.push(rs);
        }
    }

    let lines = vec![
        Line::from(row_spans),
        Line::from(Span::styled(
            hairline(area.width as usize),
            Style::default().fg(Color::DarkGray),
        )),
    ];
    f.render_widget(Paragraph::new(lines), area);
}

fn render_idle_ready(f: &mut Frame, app: &AppState, area: Rect) {
    let mut lines = vec![
        Line::from(""),
        Line::from(Span::styled(
            "  Send",
            Style::default()
                .fg(Color::White)
                .add_modifier(Modifier::BOLD),
        )),
        Line::from(Span::styled(
            "  Pick files or drop paths here to move at full dual-link speed.",
            Style::default().fg(Color::Gray),
        )),
        Line::from(""),
        Line::from(vec![
            Span::styled(
                "  ❯ ",
                Style::default()
                    .fg(Color::Yellow)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                "[F] Browse files",
                Style::default()
                    .fg(Color::Yellow)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                "   Open directory picker (Space multi-select)",
                Style::default().fg(Color::DarkGray),
            ),
        ]),
        Line::from(vec![
            Span::raw("    "),
            Span::styled(
                "[R] ",
                Style::default()
                    .fg(Color::Gray)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                if app.receive_armed {
                    "Listening (return to receive view)"
                } else {
                    "Ready to receive (0.0.0.0:9876)"
                },
                Style::default().fg(Color::Gray),
            ),
        ]),
        Line::from(vec![
            Span::raw("    "),
            Span::styled(
                "[P] ",
                Style::default()
                    .fg(Color::Gray)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!("Peer: {}   ", app.active_peer_name()),
                Style::default().fg(Color::Gray),
            ),
            Span::styled(
                "[T] ",
                Style::default()
                    .fg(Color::Gray)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!("Transport: {}", app.selected_transport_label()),
                Style::default().fg(Color::Gray),
            ),
        ]),
    ];

    if app.hotspot_available && !app.hotspot_connected {
        lines.push(Line::from(vec![
            Span::raw("    "),
            Span::styled(
                "[H] ",
                Style::default()
                    .fg(Color::Yellow)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                "Connect 5 GHz Hotspot via USB control channel",
                Style::default().fg(Color::Gray),
            ),
        ]));
    }

    if let Some(ref err) = app.receive_error {
        lines.push(Line::from(""));
        lines.push(Line::from(Span::styled(
            format!("  [!] {}", err),
            Style::default()
                .fg(Color::LightRed)
                .add_modifier(Modifier::BOLD),
        )));
    }

    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled(
        "  Tip: Paste or drag-and-drop files into the terminal, or pass paths on CLI.",
        Style::default().fg(Color::DarkGray),
    )));

    f.render_widget(Paragraph::new(lines), area);
}

fn render_queued_send(f: &mut Frame, app: &AppState, area: Rect) {
    let total_size = format_bytes(app.queue_total_bytes());
    let count = app.send_queue.len();

    let mut lines = vec![
        Line::from(""),
        Line::from(vec![
            Span::styled(
                format!(
                    "  {} item{} queued · {}",
                    count,
                    if count == 1 { "" } else { "s" },
                    total_size
                ),
                Style::default()
                    .fg(Color::White)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled("    [F] Add files   ", Style::default().fg(Color::DarkGray)),
            Span::styled("[C] Clear", Style::default().fg(Color::LightRed)),
        ]),
        Line::from(""),
    ];

    let max_list_rows = (area.height as usize).saturating_sub(11).max(3);
    let scroll_start = if app.queue_selected_index >= max_list_rows {
        app.queue_selected_index - max_list_rows + 1
    } else {
        0
    };

    for (idx, path) in app
        .send_queue
        .iter()
        .enumerate()
        .skip(scroll_start)
        .take(max_list_rows)
    {
        let is_selected = idx == app.queue_selected_index;
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("unknown");
        let size = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);

        let prefix = if is_selected { "  ❯ " } else { "    " };
        let prefix_style = if is_selected {
            Style::default()
                .fg(Color::Yellow)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(Color::DarkGray)
        };
        let name_style = if is_selected {
            Style::default()
                .fg(Color::White)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(Color::Gray)
        };

        lines.push(Line::from(vec![
            Span::styled(prefix, prefix_style),
            Span::styled(format!("{:<44}", truncate_name(name, 42)), name_style),
            Span::styled(
                format!("{:>12}", format_bytes(size)),
                Style::default().fg(Color::DarkGray),
            ),
        ]));
    }

    if count > max_list_rows {
        lines.push(Line::from(Span::styled(
            format!("    … {} total items (↑/↓ to scroll, [X] remove)", count),
            Style::default().fg(Color::DarkGray),
        )));
    }

    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled(
        format!("  {}", hairline(area.width.saturating_sub(4) as usize)),
        Style::default().fg(Color::DarkGray),
    )));
    lines.push(Line::from(vec![
        Span::styled(
            format!("  [S / Enter] Send {}", total_size),
            Style::default()
                .fg(Color::Yellow)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled("    [P] Peer: ", Style::default().fg(Color::DarkGray)),
        Span::styled(app.active_peer_name(), Style::default().fg(Color::Gray)),
        Span::styled("    [T] Mode: ", Style::default().fg(Color::DarkGray)),
        Span::styled(
            app.selected_transport_label(),
            Style::default().fg(Color::Gray),
        ),
    ]));

    if app.receive_armed {
        lines.push(Line::from(Span::styled(
            "  Listening in background · pauses automatically while sending",
            Style::default().fg(Color::DarkGray),
        )));
    }

    f.render_widget(Paragraph::new(lines), area);
}

fn render_receive_listening(f: &mut Frame, app: &AppState, area: Rect) {
    let mut lines = vec![
        Line::from(""),
        Line::from(vec![
            Span::styled(
                "  ● ",
                Style::default()
                    .fg(Color::Green)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                "Listening",
                Style::default()
                    .fg(Color::White)
                    .add_modifier(Modifier::BOLD),
            ),
        ]),
        Line::from(vec![
            Span::styled("  Saving to ", Style::default().fg(Color::Gray)),
            Span::styled(
                app.settings.resolved_download_dir().display().to_string(),
                Style::default()
                    .fg(Color::White)
                    .add_modifier(Modifier::BOLD),
            ),
        ]),
        Line::from(Span::styled(
            "  0.0.0.0:9876 · Ready for incoming transfers",
            Style::default().fg(Color::DarkGray),
        )),
    ];

    if let Some(ref err) = app.receive_error {
        lines.push(Line::from(""));
        lines.push(Line::from(Span::styled(
            format!("  [!] {}", err),
            Style::default()
                .fg(Color::LightRed)
                .add_modifier(Modifier::BOLD),
        )));
    }

    lines.push(Line::from(""));
    lines.push(Line::from(vec![
        Span::styled(
            "  [F] ",
            Style::default()
                .fg(Color::Yellow)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled("Send files instead    ", Style::default().fg(Color::Gray)),
        Span::styled(
            "[R] ",
            Style::default()
                .fg(Color::LightRed)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled("Stop listening", Style::default().fg(Color::Gray)),
    ]));

    f.render_widget(Paragraph::new(lines), area);
}

fn render_active_transfer(f: &mut Frame, app: &AppState, area: Rect, full_area: Rect) {
    let p_opt = app.active_progress.as_ref();
    let file_name = p_opt
        .map(|p| p.file_name.as_str())
        .or_else(|| {
            app.selected_file_path
                .as_ref()
                .and_then(|p| p.file_name())
                .and_then(|n| n.to_str())
        })
        .unwrap_or("preparing_transfer");

    let is_paused = p_opt.is_some_and(|p| p.status == TransferStatus::Paused);
    let bytes_transferred = p_opt.map(|p| p.bytes_transferred).unwrap_or(0);
    let total_bytes = p_opt
        .map(|p| p.file_size)
        .filter(|&s| s > 0)
        .or_else(|| {
            app.selected_file_path
                .as_ref()
                .and_then(|p| std::fs::metadata(p).ok())
                .map(|m| m.len())
        })
        .unwrap_or(0);
    let percent = p_opt.map(|p| p.percent).unwrap_or(0.0);
    let total_mbps = p_opt
        .map(|p| p.aggregate_throughput_bps / (1024.0 * 1024.0))
        .unwrap_or(0.0);
    let usb_mbps = p_opt
        .map(|p| p.usb_throughput_bps / (1024.0 * 1024.0))
        .unwrap_or(0.0);
    let wifi_mbps = p_opt
        .map(|p| p.wifi_throughput_bps / (1024.0 * 1024.0))
        .unwrap_or(0.0);
    let usb_bytes = p_opt.map(|p| p.usb_bytes_transferred).unwrap_or(0);
    let wifi_bytes = p_opt.map(|p| p.wifi_bytes_transferred).unwrap_or(0);
    let duration_secs = p_opt.map(|p| p.duration_seconds).unwrap_or(0.0);

    let is_handshaking = bytes_transferred == 0 && !is_paused;

    let direction_word = if app.active_is_outgoing {
        "Sending to"
    } else {
        "Receiving from"
    };
    let peer = p_opt
        .and_then(|p| p.peer_name.as_deref())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| app.active_peer_name());

    let eta_badge = if is_paused {
        "Paused".to_string()
    } else if is_handshaking {
        "Handshaking".to_string()
    } else {
        format!("{} left", format_eta(p_opt.and_then(|p| p.eta_seconds)))
    };

    let mut header_left = vec![
        Span::styled(
            format!("  {} ", direction_word),
            Style::default().fg(Color::Gray),
        ),
        Span::styled(
            peer,
            Style::default()
                .fg(Color::White)
                .add_modifier(Modifier::BOLD),
        ),
    ];
    if app.active_is_outgoing && app.send_queue.len() > 1 {
        header_left.push(Span::styled(
            format!(
                "  ·  File {} of {}",
                (app.current_queue_index + 1).min(app.send_queue.len()),
                app.send_queue.len()
            ),
            Style::default().fg(Color::Gray),
        ));
    }

    let left_len: usize = header_left.iter().map(|s| s.content.chars().count()).sum();
    let right_text = format!("{}  ", eta_badge);
    let avail = area.width as usize;
    if avail > left_len + right_text.len() + 2 {
        header_left.push(Span::raw(" ".repeat(avail - left_len - right_text.len())));
        header_left.push(Span::styled(
            right_text,
            Style::default().fg(if is_paused || is_handshaking {
                Color::Yellow
            } else {
                Color::Gray
            }),
        ));
    }

    let mut lines = vec![
        Line::from(header_left),
        Line::from(Span::styled(
            format!("  {}", file_name),
            Style::default()
                .fg(Color::White)
                .add_modifier(Modifier::BOLD),
        )),
    ];

    let speed_str = if is_handshaking {
        "--.-".to_string()
    } else {
        format!("{:.1}", total_mbps)
    };
    let progress_caption = if is_handshaking {
        format!("Handshaking · {}", format_bytes(total_bytes))
    } else {
        format!(
            "{} of {} · {:.0}% · {:.1}s",
            format_bytes(bytes_transferred),
            format_bytes(total_bytes),
            percent.clamp(0.0, 100.0),
            duration_secs
        )
    };

    if should_use_block_numerals(full_area.height, area.width) {
        lines.push(Line::from(""));
        let block_rows = render_block_numeral_lines(&speed_str);
        let numeral_style = if is_handshaking {
            Style::default().fg(Color::Gray).add_modifier(Modifier::BOLD)
        } else {
            Style::default()
                .fg(Color::White)
                .add_modifier(Modifier::BOLD)
        };
        for (i, row) in block_rows.iter().enumerate() {
            if i == 3 {
                lines.push(Line::from(vec![
                    Span::styled(format!("  {}", row), numeral_style),
                    Span::styled(
                        "  MB/s",
                        Style::default()
                            .fg(Color::Gray)
                            .add_modifier(Modifier::BOLD),
                    ),
                    Span::styled(
                        format!("   {}", progress_caption),
                        Style::default().fg(if is_handshaking {
                            Color::Yellow
                        } else {
                            Color::Gray
                        }),
                    ),
                ]));
            } else {
                lines.push(Line::from(Span::styled(
                    format!("  {}", row),
                    numeral_style,
                )));
            }
        }
    } else {
        lines.push(Line::from(vec![
            Span::styled(
                format!("  {} ", speed_str),
                Style::default()
                    .fg(if is_handshaking {
                        Color::Gray
                    } else {
                        Color::White
                    })
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled("MB/s", Style::default().fg(Color::Gray)),
            Span::styled(
                format!("   {}", progress_caption),
                Style::default().fg(if is_handshaking {
                    Color::Yellow
                } else {
                    Color::Gray
                }),
            ),
        ]));
    }

    lines.push(Line::from(""));

    // Single proportional continuous split progress bar
    let bar_width = (area.width.saturating_sub(4) as usize).clamp(16, 76);
    let segs = compute_split_bar(
        bar_width,
        percent,
        usb_mbps,
        wifi_mbps,
        usb_bytes,
        wifi_bytes,
    );
    lines.push(render_split_bar_line(&segs));

    let usb_failover = p_opt.is_some_and(|p| is_usb_failover(p, app.usb_connected));
    let wifi_failover = p_opt.is_some_and(is_wifi_failover);
    if usb_failover {
        lines.push(Line::from(Span::styled(
            "  [!] USB disconnected — continuing on 5 GHz Wi-Fi",
            Style::default()
                .fg(Color::LightRed)
                .add_modifier(Modifier::BOLD),
        )));
    } else if wifi_failover {
        lines.push(Line::from(Span::styled(
            "  [!] Wi-Fi disconnected — continuing on USB",
            Style::default()
                .fg(Color::LightRed)
                .add_modifier(Modifier::BOLD),
        )));
    }

    lines.push(Line::from(""));

    // 2-column calm lane readouts (dominant lane marked cleanly with Yellow, secondary with Gray)
    let usb_label_color = if !segs.dominant_is_wifi && usb_mbps > 0.05 {
        Color::Yellow
    } else {
        Color::Gray
    };
    let wifi_label_color = if segs.dominant_is_wifi && wifi_mbps > 0.05 {
        Color::Yellow
    } else {
        Color::Gray
    };

    lines.push(Line::from(vec![
        Span::styled(
            "  USB   ",
            Style::default()
                .fg(usb_label_color)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            format!("{:>6.1} MB/s", usb_mbps),
            Style::default()
                .fg(Color::White)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            format!("  {:>3}% · {:<9}", segs.usb_pct, format_bytes(usb_bytes)),
            Style::default().fg(Color::DarkGray),
        ),
        Span::styled(" │  ", Style::default().fg(Color::DarkGray)),
        Span::styled(
            "5 GHz  ",
            Style::default()
                .fg(wifi_label_color)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            format!("{:>6.1} MB/s", wifi_mbps),
            Style::default()
                .fg(Color::White)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            format!("  {:>3}% · {}", segs.wifi_pct, format_bytes(wifi_bytes)),
            Style::default().fg(Color::DarkGray),
        ),
    ]));

    if app.active_is_outgoing && app.receive_armed && app.receive_yielded_for_tx {
        lines.push(Line::from(Span::styled(
            "  Receive paused while sending · 5 GHz hotspot stays on",
            Style::default().fg(Color::DarkGray),
        )));
    }

    // Inline [D] Engine Details drawer
    if app.show_engine_details {
        let (comp_chunks, tot_chunks, retries, usb_err, wifi_err) = p_opt
            .map(|p| {
                (
                    p.completed_chunks,
                    p.total_chunks,
                    p.retry_count,
                    p.usb_errors,
                    p.wifi_errors,
                )
            })
            .unwrap_or((0, 0, 0, 0, 0));

        lines.push(Line::from(""));
        lines.push(Line::from(Span::styled(
            format!("  {}", hairline(area.width.saturating_sub(4) as usize)),
            Style::default().fg(Color::DarkGray),
        )));
        lines.push(Line::from(vec![
            Span::styled("  Engine details   ", Style::default().fg(Color::White).add_modifier(Modifier::BOLD)),
            Span::styled("Chunks: ", Style::default().fg(Color::DarkGray)),
            Span::styled(
                format!("{}/{}", comp_chunks, tot_chunks),
                Style::default().fg(Color::Gray),
            ),
            Span::styled("   Retries: ", Style::default().fg(Color::DarkGray)),
            Span::styled(
                format!("{}", retries),
                Style::default().fg(if retries > 0 { Color::Yellow } else { Color::Gray }),
            ),
            Span::styled("   Link drops: ", Style::default().fg(Color::DarkGray)),
            Span::styled(
                format!("{} USB · {} Wi-Fi", usb_err, wifi_err),
                Style::default().fg(if usb_err > 0 || wifi_err > 0 {
                    Color::LightRed
                } else {
                    Color::Gray
                }),
            ),
        ]));
        lines.push(Line::from(vec![
            Span::styled("  Integrity        ", Style::default().fg(Color::DarkGray)),
            Span::styled(
                "xxHash64 per-chunk · CRC32c end-to-end",
                Style::default().fg(Color::Gray),
            ),
        ]));
    }

    f.render_widget(Paragraph::new(lines), area);
}

fn render_verdict(
    f: &mut Frame,
    app: &AppState,
    verdict: &crate::app::CompletedVerdict,
    area: Rect,
) {
    let dir_headline = if verdict.is_outgoing {
        format!("Sent to {}", verdict.peer_name)
    } else {
        format!("Received from {}", verdict.peer_name)
    };

    let insight = summarize_bottleneck(verdict.report.as_ref(), &verdict.peer_name);

    let mut lines = vec![
        Line::from(""),
        Line::from(Span::styled(
            "  ✓ Verified",
            Style::default()
                .fg(Color::Green)
                .add_modifier(Modifier::BOLD),
        )),
        Line::from(Span::styled(
            format!("  {}", dir_headline),
            Style::default()
                .fg(Color::White)
                .add_modifier(Modifier::BOLD),
        )),
        Line::from(Span::styled(
            format!(
                "  {} · {} in {:.1}s",
                verdict.file_name,
                format_bytes(verdict.total_bytes),
                verdict.duration_secs
            ),
            Style::default().fg(Color::Gray),
        )),
        Line::from(""),
        Line::from(vec![
            Span::styled(
                format!("  {:.1} MB/s", verdict.avg_mbps),
                Style::default()
                    .fg(Color::White)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(" avg", Style::default().fg(Color::Gray)),
            Span::styled(
                format!("   ·   Peak {:.1} MB/s", verdict.peak_mbps),
                Style::default().fg(Color::Gray),
            ),
        ]),
    ];

    if verdict.usb_mbps > 0.01 || verdict.wifi_mbps > 0.01 {
        let total_split = (verdict.usb_mbps + verdict.wifi_mbps).max(0.01);
        let usb_pct = ((verdict.usb_mbps / total_split) * 100.0).round() as u16;
        let wifi_pct = 100u16.saturating_sub(usb_pct);
        lines.push(Line::from(Span::styled(
            format!(
                "  USB {:.1} MB/s ({}%)  ·  5 GHz {:.1} MB/s ({}%)",
                verdict.usb_mbps, usb_pct, verdict.wifi_mbps, wifi_pct
            ),
            Style::default().fg(Color::Gray),
        )));
    }

    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled(
        format!("  {}", hairline(area.width.saturating_sub(4) as usize)),
        Style::default().fg(Color::DarkGray),
    )));
    lines.push(Line::from(Span::styled(
        "  Transfer insight",
        Style::default().fg(Color::DarkGray),
    )));
    lines.push(Line::from(Span::styled(
        format!("  {}", insight.headline),
        Style::default()
            .fg(if insight.is_healthy {
                Color::Green
            } else {
                Color::Yellow
            })
            .add_modifier(Modifier::BOLD),
    )));
    lines.push(Line::from(Span::styled(
        format!("  {}", insight.detail),
        Style::default().fg(Color::Gray),
    )));

    if app.show_verdict_breakdown {
        lines.push(Line::from(""));
        lines.push(Line::from(Span::styled(
            format!("  {}", hairline(area.width.saturating_sub(4) as usize)),
            Style::default().fg(Color::DarkGray),
        )));
        lines.push(Line::from(Span::styled(
            "  Pipeline breakdown",
            Style::default()
                .fg(Color::White)
                .add_modifier(Modifier::BOLD),
        )));
        if insight.stages.is_empty() {
            lines.push(Line::from(Span::styled(
                "  Pipeline breakdown unavailable for this session.",
                Style::default().fg(Color::DarkGray),
            )));
        } else {
            lines.extend(render_pipeline_breakdown_lines(
                &insight,
                area.width.saturating_sub(36) as usize,
            ));
        }
    }

    f.render_widget(Paragraph::new(lines), area);
}

fn render_peer_selector(f: &mut Frame, app: &AppState, area: Rect) {
    let mut lines = vec![
        Line::from(""),
        Line::from(vec![
            Span::styled(
                "  Select Peer",
                Style::default()
                    .fg(Color::White)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled("    [R] Scan   [Esc] Close", Style::default().fg(Color::DarkGray)),
        ]),
        Line::from(Span::styled(
            format!("  {}", hairline(area.width.saturating_sub(4) as usize)),
            Style::default().fg(Color::DarkGray),
        )),
        Line::from(""),
    ];

    if app.cached_devices.is_empty() {
        lines.push(Line::from(Span::styled(
            "  No peers detected yet. Connect USB cable (ADB) or join phone hotspot.",
            Style::default().fg(Color::DarkGray),
        )));
    } else {
        for (i, dev) in app.cached_devices.iter().enumerate() {
            let is_selected = i == app.selected_device_index;
            let cursor = if is_selected { "  ❯ " } else { "    " };
            let name = if is_selected {
                app.active_peer_name()
            } else {
                crate::app::clean_device_display_name(&dev.device_name)
            };
            lines.push(Line::from(vec![
                Span::styled(
                    cursor,
                    Style::default()
                        .fg(if is_selected {
                            Color::Yellow
                        } else {
                            Color::DarkGray
                        })
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    format!("{:<26}", name),
                    Style::default()
                        .fg(if is_selected {
                            Color::White
                        } else {
                            Color::Gray
                        })
                        .add_modifier(if is_selected {
                            Modifier::BOLD
                        } else {
                            Modifier::empty()
                        }),
                ),
                Span::styled(
                    format!("{:<26}", dev.transport),
                    Style::default().fg(Color::Gray),
                ),
                Span::styled(
                    if dev.is_connected {
                        "● Connected"
                    } else {
                        "○ Offline"
                    },
                    Style::default().fg(if dev.is_connected {
                        Color::Green
                    } else {
                        Color::DarkGray
                    }),
                ),
            ]));
        }
    }

    f.render_widget(Paragraph::new(lines), area);
}

fn render_transport_selector(f: &mut Frame, app: &AppState, area: Rect) {
    let mut lines = vec![
        Line::from(""),
        Line::from(vec![
            Span::styled(
                "  Select Transport Mode",
                Style::default()
                    .fg(Color::White)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled("    [1-4] Apply   [Esc] Close", Style::default().fg(Color::DarkGray)),
        ]),
        Line::from(Span::styled(
            format!("  {}", hairline(area.width.saturating_sub(4) as usize)),
            Style::default().fg(Color::DarkGray),
        )),
        Line::from(""),
    ];

    for (i, (label, desc, _)) in TRANSPORT_MODES.iter().enumerate() {
        let is_selected = i == app.selected_transport_index;
        let cursor = if is_selected { "  ❯ " } else { "    " };
        lines.push(Line::from(vec![
            Span::styled(
                cursor,
                Style::default()
                    .fg(if is_selected {
                        Color::Yellow
                    } else {
                        Color::DarkGray
                    })
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(format!("[{}] ", i + 1), Style::default().fg(Color::DarkGray)),
            Span::styled(
                format!("{:<20}", label),
                Style::default()
                    .fg(if is_selected {
                        Color::White
                    } else {
                        Color::Gray
                    })
                    .add_modifier(if is_selected {
                        Modifier::BOLD
                    } else {
                        Modifier::empty()
                    }),
            ),
            Span::styled(*desc, Style::default().fg(Color::DarkGray)),
        ]));
    }

    f.render_widget(Paragraph::new(lines), area);
}

fn truncate_name(name: &str, max_chars: usize) -> String {
    let count = name.chars().count();
    if count <= max_chars {
        name.to_string()
    } else if max_chars > 1 {
        let kept: String = name.chars().take(max_chars - 1).collect();
        format!("{}…", kept)
    } else {
        name.chars().take(max_chars).collect()
    }
}
