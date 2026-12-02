use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use ratatui::Frame;

use crate::app::{AppState, InputTarget, SettingsField};
use crate::ui::hairline;

pub fn render_settings(f: &mut Frame, app: &AppState, area: Rect) {
    let mut lines = vec![
        Line::from(""),
        Line::from(Span::styled(
            "  Device, Storage & Link Defaults",
            Style::default()
                .fg(Color::White)
                .add_modifier(Modifier::BOLD),
        )),
        Line::from(Span::styled(
            format!("  {}", hairline(area.width.saturating_sub(4) as usize)),
            Style::default().fg(Color::DarkGray),
        )),
        Line::from(""),
    ];

    for (idx, &field) in SettingsField::ALL.iter().enumerate() {
        let is_selected = idx == app.settings_index;
        let (label, value, hint, is_editing_this) = match field {
            SettingsField::DeviceName => {
                let editing = app.input_target == InputTarget::SettingsDeviceName;
                (
                    "Device Name",
                    if editing {
                        format!("{}_", app.edit_buffer)
                    } else {
                        app.settings.device_name.clone()
                    },
                    "Broadcast in peer discovery handshakes",
                    editing,
                )
            }
            SettingsField::DownloadDir => {
                let editing = app.input_target == InputTarget::SettingsDownloadDir;
                (
                    "Download Folder",
                    if editing {
                        format!("{}_", app.edit_buffer)
                    } else {
                        app.settings.download_dir.clone()
                    },
                    "Target directory for received files (~ supported)",
                    editing,
                )
            }
            SettingsField::TransportPref => (
                "Default Transport",
                app.settings.transport_pref.clone(),
                "Automatic · Combined · USB only · Wi-Fi Direct only",
                false,
            ),
            SettingsField::P2pBand => (
                "Wi-Fi Direct Band",
                app.settings.p2p_band.clone(),
                "5 GHz (Primary) · 2.4 GHz (Fallback)",
                false,
            ),
            SettingsField::PollInterval => (
                "Progress Poll Interval",
                format!("{} ms", app.settings.poll_interval_ms),
                "150 ms · 250 ms · 500 ms",
                false,
            ),
        };

        let cursor = if is_selected { "  ❯ " } else { "    " };
        let label_style = Style::default()
            .fg(if is_selected { Color::White } else { Color::Gray })
            .add_modifier(if is_selected {
                Modifier::BOLD
            } else {
                Modifier::empty()
            });
        let value_style = if is_editing_this {
            Style::default()
                .fg(Color::Yellow)
                .add_modifier(Modifier::BOLD)
        } else if is_selected {
            Style::default()
                .fg(Color::White)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(Color::Gray)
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
            Span::styled(format!("{:<24}", label), label_style),
            Span::styled(format!("{:<30}", value), value_style),
        ]));
        lines.push(Line::from(Span::styled(
            format!("      {}", hint),
            Style::default().fg(Color::DarkGray),
        )));
        lines.push(Line::from(""));
    }

    f.render_widget(Paragraph::new(lines), area);
}
