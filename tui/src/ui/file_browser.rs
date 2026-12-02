use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use ratatui::Frame;

use crate::app::AppState;
use crate::ui::{format_bytes, hairline};

pub fn render_file_browser(f: &mut Frame, app: &AppState, area: Rect) {
    let has_queue = !app.send_queue.is_empty();
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(2), // Directory + search banner
            Constraint::Min(6),    // File list
            Constraint::Length(if has_queue { 2 } else { 0 }), // Queue summary
        ])
        .split(area);

    let mut banner_spans = vec![
        Span::styled("  Directory  ", Style::default().fg(Color::DarkGray)),
        Span::styled(
            app.browser_current_dir.display().to_string(),
            Style::default()
                .fg(Color::White)
                .add_modifier(Modifier::BOLD),
        ),
    ];

    if !app.file_search_query.is_empty() {
        banner_spans.push(Span::styled("   Filter: ", Style::default().fg(Color::Gray)));
        banner_spans.push(Span::styled(
            format!("\"{}\"", app.file_search_query),
            Style::default()
                .fg(Color::Yellow)
                .add_modifier(Modifier::BOLD),
        ));
    }

    let banner_lines = vec![
        Line::from(banner_spans),
        Line::from(Span::styled(
            hairline(chunks[0].width as usize),
            Style::default().fg(Color::DarkGray),
        )),
    ];
    f.render_widget(Paragraph::new(banner_lines), chunks[0]);

    // Directory entries
    let mut lines = Vec::new();
    let is_parent_selected = app.browser_selected_index == 0;
    lines.push(Line::from(vec![
        Span::styled(
            if is_parent_selected { "  ❯ " } else { "    " },
            Style::default()
                .fg(if is_parent_selected {
                    Color::Yellow
                } else {
                    Color::DarkGray
                })
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            ".. (Parent Directory)",
            Style::default()
                .fg(if is_parent_selected {
                    Color::White
                } else {
                    Color::Gray
                })
                .add_modifier(if is_parent_selected {
                    Modifier::BOLD
                } else {
                    Modifier::empty()
                }),
        ),
    ]));

    for (i, path) in app.browser_entries.iter().enumerate() {
        let is_selected = (i + 1) == app.browser_selected_index;
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("?");
        let is_dir = path.is_dir();
        let is_in_queue = if is_dir {
            !app.send_queue.is_empty() && app.send_queue.iter().any(|f| f.starts_with(path))
        } else {
            app.send_queue.contains(path)
        };

        let mark = if is_in_queue {
            Span::styled(
                "[✓] ",
                Style::default()
                    .fg(Color::Green)
                    .add_modifier(Modifier::BOLD),
            )
        } else {
            Span::styled("[ ] ", Style::default().fg(Color::DarkGray))
        };

        let (label, size_str, style) = if is_dir {
            (
                format!("{}/", name),
                "<DIR>".to_string(),
                Style::default()
                    .fg(Color::White)
                    .add_modifier(if is_selected {
                        Modifier::BOLD
                    } else {
                        Modifier::empty()
                    }),
            )
        } else {
            let size = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
            (
                name.to_string(),
                format_bytes(size),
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
            )
        };

        lines.push(Line::from(vec![
            Span::styled(
                if is_selected { "  ❯ " } else { "    " },
                Style::default()
                    .fg(if is_selected {
                        Color::Yellow
                    } else {
                        Color::DarkGray
                    })
                    .add_modifier(Modifier::BOLD),
            ),
            mark,
            Span::styled(format!("{:<44}", label), style),
            Span::styled(
                format!("{:>12}", size_str),
                Style::default().fg(Color::DarkGray),
            ),
        ]));
    }

    if app.browser_entries.is_empty() {
        lines.push(Line::from(""));
        lines.push(Line::from(Span::styled(
            "    (Empty directory)",
            Style::default().fg(Color::DarkGray),
        )));
    }

    let visible_rows = (chunks[1].height as usize).max(1);
    let scroll_y = if app.browser_selected_index >= visible_rows {
        (app.browser_selected_index - visible_rows + 1) as u16
    } else {
        0
    };

    f.render_widget(Paragraph::new(lines).scroll((scroll_y, 0)), chunks[1]);

    if has_queue {
        let queue_lines = vec![
            Line::from(Span::styled(
                hairline(chunks[2].width as usize),
                Style::default().fg(Color::DarkGray),
            )),
            Line::from(vec![
                Span::styled(
                    format!(
                        "  Queued: {} file(s) ({})",
                        app.send_queue.len(),
                        format_bytes(app.queue_total_bytes())
                    ),
                    Style::default()
                        .fg(Color::White)
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled("   [Tab/S] ", Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
                Span::styled("Return to Hub", Style::default().fg(Color::Gray)),
                Span::styled("   [C] ", Style::default().fg(Color::LightRed).add_modifier(Modifier::BOLD)),
                Span::styled("Clear", Style::default().fg(Color::Gray)),
            ]),
        ];
        f.render_widget(Paragraph::new(queue_lines), chunks[2]);
    }
}
