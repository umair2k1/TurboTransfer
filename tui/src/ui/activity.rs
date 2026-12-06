use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use ratatui::Frame;
use turbotransfer_core::manifest::{TransferRole, TransferStatus};

use crate::app::{ActivityInspector, ActivityTab, AppState};
use crate::telemetry::summarize_bottleneck;
use crate::ui::{format_bytes, hairline, render_pipeline_breakdown_lines};

pub fn render_activity(f: &mut Frame, app: &AppState, area: Rect) {
    if let Some(ref insp) = app.activity_inspector {
        render_inspector_drawer(f, app, insp, area);
        return;
    }

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(2), // Sub-tab filter strip + hairline
            Constraint::Min(8),    // Table rows
        ])
        .split(area);

    let filtered = app.filtered_activity_transfers();
    let total_moved: u64 = filtered.iter().map(|t| t.file_size).sum();

    let mut sub_spans = vec![Span::raw("  ")];
    for (idx, &tab) in ActivityTab::ALL.iter().enumerate() {
        if idx > 0 {
            sub_spans.push(Span::styled("  ·  ", Style::default().fg(Color::DarkGray)));
        }
        let active = tab == app.activity_tab;
        sub_spans.push(Span::styled(
            tab.title(),
            Style::default()
                .fg(if active { Color::White } else { Color::DarkGray })
                .add_modifier(if active {
                    Modifier::BOLD | Modifier::UNDERLINED
                } else {
                    Modifier::empty()
                }),
        ));
    }

    let right_info = format!(
        "{} session(s) · {} moved  ",
        filtered.len(),
        format_bytes(total_moved)
    );
    let left_len: usize = sub_spans.iter().map(|s| s.content.chars().count()).sum();
    let avail = chunks[0].width as usize;
    if avail > left_len + right_info.len() + 2 {
        sub_spans.push(Span::raw(" ".repeat(avail - left_len - right_info.len())));
        sub_spans.push(Span::styled(right_info, Style::default().fg(Color::Gray)));
    }

    let sub_lines = vec![
        Line::from(sub_spans),
        Line::from(Span::styled(
            hairline(chunks[0].width as usize),
            Style::default().fg(Color::DarkGray),
        )),
    ];
    f.render_widget(Paragraph::new(sub_lines), chunks[0]);

    let mut lines = vec![
        Line::from(vec![
            Span::raw("    "),
            Span::styled(
                format!("{:<30}", "FILE"),
                Style::default()
                    .fg(Color::DarkGray)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!("{:<12}", "SIZE"),
                Style::default()
                    .fg(Color::DarkGray)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!("{:<6}", "DIR"),
                Style::default()
                    .fg(Color::DarkGray)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!("{:<14}", "STATUS"),
                Style::default()
                    .fg(Color::DarkGray)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                "SESSION ID",
                Style::default()
                    .fg(Color::DarkGray)
                    .add_modifier(Modifier::BOLD),
            ),
        ]),
        Line::from(Span::styled(
            format!("  {}", hairline(chunks[1].width.saturating_sub(4) as usize)),
            Style::default().fg(Color::DarkGray),
        )),
    ];

    if filtered.is_empty() {
        lines.push(Line::from(""));
        lines.push(Line::from(Span::styled(
            "    No transfers recorded in this filter.",
            Style::default().fg(Color::DarkGray),
        )));
    } else {
        for (i, t) in filtered.iter().enumerate() {
            let is_selected = i == app.selected_transfer_index;
            let cursor = if is_selected { "  ❯ " } else { "    " };
            let name_style = Style::default()
                .fg(if is_selected { Color::White } else { Color::Gray })
                .add_modifier(if is_selected {
                    Modifier::BOLD
                } else {
                    Modifier::empty()
                });

            let role_str = match t.role {
                TransferRole::Sender => "TX",
                TransferRole::Receiver => "RX",
            };

            let (status_str, status_style) = match t.status {
                TransferStatus::InProgress => (
                    "ACTIVE",
                    Style::default()
                        .fg(Color::Yellow)
                        .add_modifier(Modifier::BOLD),
                ),
                TransferStatus::Completed => ("VERIFIED", Style::default().fg(Color::Green)),
                TransferStatus::Paused => ("PAUSED", Style::default().fg(Color::Yellow)),
                TransferStatus::Failed => (
                    "FAILED",
                    Style::default()
                        .fg(Color::LightRed)
                        .add_modifier(Modifier::BOLD),
                ),
                TransferStatus::Cancelled => ("CANCELLED", Style::default().fg(Color::DarkGray)),
            };

            let short_id = t.transfer_id.to_string();
            let short_id = short_id.get(..8).unwrap_or(&short_id);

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
                Span::styled(format!("{:<30}", truncate(&t.file_name, 28)), name_style),
                Span::styled(
                    format!("{:<12}", format_bytes(t.file_size)),
                    Style::default().fg(Color::Gray),
                ),
                Span::styled(format!("{:<6}", role_str), Style::default().fg(Color::DarkGray)),
                Span::styled(format!("{:<14}", status_str), status_style),
                Span::styled(short_id.to_string(), Style::default().fg(Color::DarkGray)),
            ]));
        }
    }

    let visible_rows = chunks[1].height.saturating_sub(2) as usize;
    let scroll_y = if visible_rows > 0 && app.selected_transfer_index >= visible_rows {
        (app.selected_transfer_index - visible_rows + 1) as u16
    } else {
        0
    };

    f.render_widget(Paragraph::new(lines).scroll((scroll_y, 0)), chunks[1]);
}

fn render_inspector_drawer(
    f: &mut Frame,
    app: &AppState,
    insp: &ActivityInspector,
    area: Rect,
) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3), // Drawer Header
            Constraint::Min(6),    // Breakdown or Scrollable Engine Logs
        ])
        .split(area);

    let role_label = match insp.summary.role {
        TransferRole::Sender => "Sent",
        TransferRole::Receiver => "Received",
    };

    let header_lines = vec![
        Line::from(vec![
            Span::styled(
                format!("  {}  ", insp.summary.file_name),
                Style::default()
                    .fg(Color::White)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!("{} · {}", role_label, format_bytes(insp.summary.file_size)),
                Style::default().fg(Color::Gray),
            ),
        ]),
        Line::from(vec![
            Span::styled(
                if insp.show_logs {
                    "  Breakdown   "
                } else {
                    "  ❯ Breakdown   "
                },
                Style::default()
                    .fg(if insp.show_logs {
                        Color::DarkGray
                    } else {
                        Color::Yellow
                    })
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                if insp.show_logs {
                    "❯ Engine logs"
                } else {
                    "Engine logs"
                },
                Style::default()
                    .fg(if insp.show_logs {
                        Color::Yellow
                    } else {
                        Color::DarkGray
                    })
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                "    [L] Switch view   [Esc] Close",
                Style::default().fg(Color::DarkGray),
            ),
        ]),
        Line::from(Span::styled(
            hairline(chunks[0].width as usize),
            Style::default().fg(Color::DarkGray),
        )),
    ];
    f.render_widget(Paragraph::new(header_lines), chunks[0]);

    if insp.loading {
        let p = Paragraph::new(vec![
            Line::from(""),
            Line::from(Span::styled(
                "  Loading pipeline metrics and engine logs…",
                Style::default().fg(Color::Gray),
            )),
        ]);
        f.render_widget(p, chunks[1]);
        return;
    }

    if insp.show_logs {
        let mut lines = Vec::new();
        if insp.log_lines.is_empty() {
            lines.push(Line::from(""));
            lines.push(Line::from(Span::styled(
                "  No engine log events recorded for this transfer.",
                Style::default().fg(Color::DarkGray),
            )));
        } else {
            for row in &insp.log_lines {
                let style = if row.contains("ERROR") || row.contains("WARN") {
                    Style::default().fg(Color::LightRed)
                } else if row.contains("FINALIZE") {
                    Style::default().fg(Color::Green)
                } else {
                    Style::default().fg(Color::Gray)
                };
                lines.push(Line::from(Span::styled(format!("  {}", row), style)));
            }
        }
        let scroll = insp
            .log_scroll
            .min(lines.len().saturating_sub(chunks[1].height as usize)) as u16;
        f.render_widget(Paragraph::new(lines).scroll((scroll, 0)), chunks[1]);
        return;
    }

    // Breakdown view
    let mut lines = vec![Line::from("")];
    let peer = insp
        .summary
        .peer_name
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| app.active_peer_name());
    let insight = summarize_bottleneck(insp.report.as_ref(), &peer);

    if let Some(ref rep) = insp.report {
        lines.push(Line::from(vec![
            Span::styled("  Average  ", Style::default().fg(Color::DarkGray)),
            Span::styled(
                format!("{:.1} MB/s", rep.avg_throughput_mbps),
                Style::default()
                    .fg(Color::White)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled("    Peak  ", Style::default().fg(Color::DarkGray)),
            Span::styled(
                format!("{:.1} MB/s", rep.peak_throughput_mbps),
                Style::default().fg(Color::Gray),
            ),
            Span::styled("    Duration  ", Style::default().fg(Color::DarkGray)),
            Span::styled(
                format!("{:.2}s", rep.total_duration_ms as f64 / 1000.0),
                Style::default().fg(Color::Gray),
            ),
        ]));
        lines.push(Line::from(""));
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
        lines.push(Line::from(""));

        lines.push(Line::from(Span::styled(
            "  4-Stage Pipeline",
            Style::default()
                .fg(Color::White)
                .add_modifier(Modifier::BOLD),
        )));
        lines.extend(render_pipeline_breakdown_lines(
            &insight,
            chunks[1].width.saturating_sub(36) as usize,
        ));

        if !rep.channels.is_empty() {
            lines.push(Line::from(""));
            lines.push(Line::from(Span::styled(
                "  Channel RTT & Reliability",
                Style::default()
                    .fg(Color::White)
                    .add_modifier(Modifier::BOLD),
            )));
            for ch in &rep.channels {
                lines.push(Line::from(vec![
                    Span::styled(format!("  {:<12}", ch.channel_name), Style::default().fg(Color::Gray)),
                    Span::styled(
                        format!("{:>6.1} MB/s", ch.throughput_mbps),
                        Style::default().fg(Color::White),
                    ),
                    Span::styled(
                        format!(
                            "   RTT avg {:.1}ms (p95 {:.1}ms)   NACKs: {}   Drops: {}",
                            ch.avg_rtt_ms, ch.p95_rtt_ms, ch.nack_count, ch.disconnect_count
                        ),
                        Style::default().fg(Color::DarkGray),
                    ),
                ]));
            }
        }

        if !insight.recommendations.is_empty() {
            lines.push(Line::from(""));
            lines.push(Line::from(Span::styled(
                "  Recommendations",
                Style::default()
                    .fg(Color::White)
                    .add_modifier(Modifier::BOLD),
            )));
            for rec in &insight.recommendations {
                lines.push(Line::from(Span::styled(
                    format!("  • {}", rec),
                    Style::default().fg(Color::Gray),
                )));
            }
        }
    } else {
        lines.push(Line::from(Span::styled(
            "  No exported pipeline report found on disk for this session.",
            Style::default().fg(Color::DarkGray),
        )));
        if !insp.log_lines.is_empty() {
            lines.push(Line::from(Span::styled(
                "  Press [L] to inspect available log lines.",
                Style::default().fg(Color::Gray),
            )));
        }
    }

    f.render_widget(Paragraph::new(lines), chunks[1]);
}

fn truncate(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        s.to_string()
    } else if max_chars > 1 {
        let part: String = s.chars().take(max_chars - 1).collect();
        format!("{}…", part)
    } else {
        s.chars().take(max_chars).collect()
    }
}
