use std::path::{Path, PathBuf};

use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use turbotransfer_core::manifest::TransferStatus;

use crate::app::{
    AppState, HubOverlay, InputTarget, Screen, SettingsField, BENCHMARK_SIZES, TRANSPORT_MODES,
};
use crate::config::expand_tilde;

/// Handles incoming keyboard events across the 4-tab workspace and inline overlays.
pub fn handle_key_event(app: &mut AppState, key: KeyEvent) {
    if key.kind != KeyEventKind::Press {
        return;
    }

    // Global Ctrl+C exit
    if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
        app.running = false;
        return;
    }

    // Inline text editor intercepts all keystrokes
    if app.is_editing() {
        match key.code {
            KeyCode::Enter => app.commit_inline_edit(),
            KeyCode::Esc => app.cancel_inline_edit(),
            KeyCode::Backspace => {
                app.edit_buffer.pop();
            }
            KeyCode::Char(c)
                if !key.modifiers.contains(KeyModifiers::CONTROL)
                    && !key.modifiers.contains(KeyModifiers::ALT) =>
            {
                app.edit_buffer.push(c);
            }
            _ => {}
        }
        return;
    }

    // Top-level 1..4 workspace shortcuts when no modal/overlay/browser captures digits
    let digit_nav_allowed = match app.current_screen {
        Screen::FileBrowser => false,
        Screen::Hub => app.hub_overlay != HubOverlay::TransportSelector,
        Screen::Activity => app.activity_inspector.is_none(),
        Screen::Tune | Screen::Settings => true,
    };

    if digit_nav_allowed {
        match key.code {
            KeyCode::Char('1') => {
                app.navigate_to(Screen::Hub);
                return;
            }
            KeyCode::Char('2') => {
                app.navigate_to(Screen::Activity);
                return;
            }
            KeyCode::Char('3') => {
                app.navigate_to(Screen::Tune);
                return;
            }
            KeyCode::Char('4') => {
                app.navigate_to(Screen::Settings);
                return;
            }
            _ => {}
        }
    }

    match app.current_screen {
        Screen::Hub => handle_hub_key(app, key),
        Screen::FileBrowser => handle_file_browser_key(app, key),
        Screen::Activity => handle_activity_key(app, key),
        Screen::Tune => handle_tune_key(app, key),
        Screen::Settings => handle_settings_key(app, key),
    }
}

fn handle_hub_key(app: &mut AppState, key: KeyEvent) {
    match app.hub_overlay {
        HubOverlay::PeerSelector => {
            let max_len = app.cached_devices.len().max(1);
            match key.code {
                KeyCode::Up | KeyCode::Char('k') => {
                    app.selected_device_index = if app.selected_device_index == 0 {
                        max_len - 1
                    } else {
                        app.selected_device_index - 1
                    };
                }
                KeyCode::Down | KeyCode::Char('j') => {
                    app.selected_device_index = (app.selected_device_index + 1) % max_len;
                }
                KeyCode::Char('r') | KeyCode::Char('R') => {
                    app.refresh_devices_async();
                    app.status_message = Some("Scanning for peers…".to_string());
                }
                KeyCode::Enter => {
                    app.target_device_id = app.selected_device().map(|d| d.device_id);
                    app.refresh_saved_calibration();
                    app.hub_overlay = HubOverlay::None;
                    if let Some(dev) = app.selected_device() {
                        app.status_message = Some(format!("Selected peer: {}", dev.device_name));
                    }
                }
                KeyCode::Esc | KeyCode::Char('p') | KeyCode::Char('P') => {
                    app.hub_overlay = HubOverlay::None;
                }
                _ => {}
            }
            return;
        }
        HubOverlay::TransportSelector => {
            match key.code {
                KeyCode::Up | KeyCode::Char('k') => {
                    app.selected_transport_index = if app.selected_transport_index == 0 {
                        TRANSPORT_MODES.len() - 1
                    } else {
                        app.selected_transport_index - 1
                    };
                }
                KeyCode::Down | KeyCode::Char('j') => {
                    app.selected_transport_index =
                        (app.selected_transport_index + 1) % TRANSPORT_MODES.len();
                }
                KeyCode::Char('1') => {
                    app.apply_transport_index(0);
                    app.hub_overlay = HubOverlay::None;
                }
                KeyCode::Char('2') => {
                    app.apply_transport_index(1);
                    app.hub_overlay = HubOverlay::None;
                }
                KeyCode::Char('3') => {
                    app.apply_transport_index(2);
                    app.hub_overlay = HubOverlay::None;
                }
                KeyCode::Char('4') => {
                    app.apply_transport_index(3);
                    app.hub_overlay = HubOverlay::None;
                }
                KeyCode::Enter => {
                    app.apply_transport_index(app.selected_transport_index);
                    app.hub_overlay = HubOverlay::None;
                }
                KeyCode::Esc | KeyCode::Char('t') | KeyCode::Char('T') => {
                    app.hub_overlay = HubOverlay::None;
                }
                _ => {}
            }
            return;
        }
        HubOverlay::None => {}
    }

    // Active Transfer state
    if app.active_transfer_id.is_some() || app.is_starting_transfer {
        let is_paused = app
            .active_progress
            .as_ref()
            .is_some_and(|p| p.status == TransferStatus::Paused);
        match key.code {
            KeyCode::Char('p') | KeyCode::Char('P') => {
                if is_paused {
                    app.resume_active();
                } else {
                    app.pause_active();
                }
            }
            KeyCode::Char('r') | KeyCode::Char('R') => {
                if is_paused {
                    app.resume_active();
                }
            }
            KeyCode::Char('c') | KeyCode::Char('C') => {
                app.cancel_active();
            }
            KeyCode::Char('d') | KeyCode::Char('D') => {
                app.show_engine_details = !app.show_engine_details;
            }
            KeyCode::Esc if app.show_engine_details => {
                app.show_engine_details = false;
            }
            _ => {}
        }
        return;
    }

    // Verdict Complete state
    if app.completed_verdict.is_some() {
        match key.code {
            KeyCode::Char('b') | KeyCode::Char('B') | KeyCode::Char('d') | KeyCode::Char('D') => {
                app.show_verdict_breakdown = !app.show_verdict_breakdown;
            }
            KeyCode::Esc | KeyCode::Enter => {
                if app.show_verdict_breakdown {
                    app.show_verdict_breakdown = false;
                } else {
                    app.completed_verdict = None;
                }
            }
            KeyCode::Char('f') | KeyCode::Char('F') => {
                app.completed_verdict = None;
                app.show_verdict_breakdown = false;
                app.navigate_to(Screen::FileBrowser);
            }
            KeyCode::Char('r') | KeyCode::Char('R') => {
                app.completed_verdict = None;
                app.show_verdict_breakdown = false;
                app.toggle_receive_mode();
            }
            KeyCode::Char('q') | KeyCode::Char('Q') => {
                app.running = false;
            }
            _ => {}
        }
        return;
    }

    // Ready / Queued / Armed Receive Listening states
    match key.code {
        KeyCode::Char('f') | KeyCode::Char('F') => {
            app.navigate_to(Screen::FileBrowser);
        }
        KeyCode::Char('r') | KeyCode::Char('R') => {
            app.toggle_receive_mode();
        }
        KeyCode::Char('h') | KeyCode::Char('H') => {
            if app.hotspot_available && !app.hotspot_connected {
                app.connect_hotspot_async();
            } else if app.hotspot_connected {
                app.status_message = Some("5 GHz Hotspot already connected".to_string());
            } else {
                app.connect_hotspot_async();
            }
        }
        KeyCode::Char('p') | KeyCode::Char('P') => {
            app.hub_overlay = HubOverlay::PeerSelector;
            app.refresh_devices_async();
        }
        KeyCode::Char('t') | KeyCode::Char('T') => {
            app.hub_overlay = HubOverlay::TransportSelector;
        }
        KeyCode::Char('s') | KeyCode::Char('S') => {
            if !app.send_queue.is_empty() {
                app.start_send_queue();
            } else if app.receive_armed && !app.hub_show_send_while_armed {
                app.hub_show_send_while_armed = true;
            } else {
                app.navigate_to(Screen::FileBrowser);
            }
        }
        KeyCode::Enter => {
            if !app.send_queue.is_empty() {
                app.start_send_queue();
            } else {
                app.navigate_to(Screen::FileBrowser);
            }
        }
        KeyCode::Up | KeyCode::Char('k') if !app.send_queue.is_empty() => {
            let len = app.send_queue.len();
            app.queue_selected_index = if app.queue_selected_index == 0 {
                len - 1
            } else {
                app.queue_selected_index - 1
            };
        }
        KeyCode::Down | KeyCode::Char('j') if !app.send_queue.is_empty() => {
            app.queue_selected_index = (app.queue_selected_index + 1) % app.send_queue.len();
        }
        KeyCode::Char('x') | KeyCode::Char('X') | KeyCode::Delete | KeyCode::Backspace
            if !app.send_queue.is_empty() =>
        {
            if app.queue_selected_index < app.send_queue.len() {
                let removed = app.send_queue.remove(app.queue_selected_index);
                let name = removed
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("item");
                app.status_message = Some(format!("Removed '{}' from queue", name));
                app.selected_file_path = app.send_queue.first().cloned();
                app.clamp_queue_selection();
            }
        }
        KeyCode::Char('c') | KeyCode::Char('C') if !app.send_queue.is_empty() => {
            app.send_queue.clear();
            app.selected_file_path = None;
            app.queue_selected_index = 0;
            app.status_message = Some("Cleared send queue".to_string());
        }
        KeyCode::Esc => {
            if app.receive_armed && app.hub_show_send_while_armed {
                app.hub_show_send_while_armed = false;
            }
        }
        KeyCode::Char('q') | KeyCode::Char('Q') => {
            app.running = false;
        }
        _ => {}
    }
}

fn handle_file_browser_key(app: &mut AppState, key: KeyEvent) {
    match key.code {
        KeyCode::Up => {
            let max_len = app.browser_entries.len() + 1;
            if app.browser_selected_index == 0 {
                app.browser_selected_index = max_len - 1;
            } else {
                app.browser_selected_index -= 1;
            }
        }
        KeyCode::Down => {
            let max_len = app.browser_entries.len() + 1;
            app.browser_selected_index = (app.browser_selected_index + 1) % max_len;
        }
        KeyCode::Home => {
            app.browser_selected_index = 0;
        }
        KeyCode::End => {
            app.browser_selected_index = app.browser_entries.len();
        }
        KeyCode::PageUp => {
            app.browser_selected_index = app.browser_selected_index.saturating_sub(10);
        }
        KeyCode::PageDown => {
            let max_len = app.browser_entries.len() + 1;
            app.browser_selected_index = (app.browser_selected_index + 10).min(max_len - 1);
        }
        KeyCode::Backspace => {
            if !app.handle_browser_backspace() {
                if let Some(parent) = app.browser_current_dir.parent().map(|p| p.to_path_buf()) {
                    app.browser_current_dir = parent;
                    app.refresh_browser_entries();
                }
            }
        }
        KeyCode::Left => {
            app.clear_browser_search();
            if let Some(parent) = app.browser_current_dir.parent().map(|p| p.to_path_buf()) {
                app.browser_current_dir = parent;
                app.refresh_browser_entries();
            }
        }
        KeyCode::Enter | KeyCode::Right => {
            app.clear_browser_search();
            if app.browser_selected_index == 0 {
                if let Some(parent) = app.browser_current_dir.parent().map(|p| p.to_path_buf()) {
                    app.browser_current_dir = parent;
                    app.refresh_browser_entries();
                }
            } else {
                let entry_idx = app.browser_selected_index - 1;
                if let Some(path) = app.browser_entries.get(entry_idx).cloned() {
                    if path.is_dir() {
                        app.browser_current_dir = path;
                        app.refresh_browser_entries();
                    } else {
                        if !app.send_queue.contains(&path) {
                            app.send_queue.push(path.clone());
                        }
                        app.selected_file_path = Some(path);
                        app.clamp_queue_selection();
                        app.navigate_to(Screen::Hub);
                    }
                }
            }
        }
        KeyCode::Esc => {
            if !app.file_search_query.is_empty() {
                app.clear_browser_search();
            } else {
                app.navigate_to(Screen::Hub);
            }
        }
        KeyCode::Tab => {
            app.selected_file_path = app.send_queue.first().cloned();
            app.navigate_to(Screen::Hub);
        }
        KeyCode::Char(' ') => {
            app.toggle_browser_selection();
        }
        KeyCode::Char('s') | KeyCode::Char('S')
            if app.file_search_query.is_empty() && !app.send_queue.is_empty() =>
        {
            app.selected_file_path = app.send_queue.first().cloned();
            app.navigate_to(Screen::Hub);
        }
        KeyCode::Char('c') | KeyCode::Char('C')
            if app.file_search_query.is_empty() && !app.send_queue.is_empty() =>
        {
            app.send_queue.clear();
            app.selected_file_path = None;
            app.queue_selected_index = 0;
            app.status_message = Some("Cleared send queue".to_string());
        }
        KeyCode::Char(c) => {
            app.handle_browser_type_ahead(c);
        }
        _ => {}
    }
}

fn handle_activity_key(app: &mut AppState, key: KeyEvent) {
    if let Some(ref mut insp) = app.activity_inspector {
        let max_scroll = insp.log_lines.len().saturating_sub(1);
        match key.code {
            KeyCode::Char('l') | KeyCode::Char('L') => {
                insp.show_logs = !insp.show_logs;
            }
            KeyCode::Up | KeyCode::Char('k') => {
                insp.log_scroll = insp.log_scroll.saturating_sub(1);
            }
            KeyCode::Down | KeyCode::Char('j') => {
                insp.log_scroll = (insp.log_scroll + 1).min(max_scroll);
            }
            KeyCode::PageUp => {
                insp.log_scroll = insp.log_scroll.saturating_sub(10);
            }
            KeyCode::PageDown => {
                insp.log_scroll = (insp.log_scroll + 10).min(max_scroll);
            }
            KeyCode::Home => {
                insp.log_scroll = 0;
            }
            KeyCode::End => {
                insp.log_scroll = max_scroll;
            }
            KeyCode::Esc | KeyCode::Char('b') | KeyCode::Char('B') | KeyCode::Char('d') | KeyCode::Char('D') => {
                app.activity_inspector = None;
            }
            KeyCode::Enter => {
                let status = insp.summary.status;
                if status == TransferStatus::Paused || status == TransferStatus::Failed {
                    app.activity_inspector = None;
                    app.activate_selected_activity_row();
                } else {
                    insp.show_logs = !insp.show_logs;
                }
            }
            _ => {}
        }
        return;
    }

    let len = app.filtered_activity_transfers().len();
    match key.code {
        KeyCode::Tab | KeyCode::Right => app.next_activity_tab(),
        KeyCode::BackTab | KeyCode::Left => app.prev_activity_tab(),
        KeyCode::Up | KeyCode::Char('k') => {
            if len > 0 {
                app.selected_transfer_index = if app.selected_transfer_index == 0 {
                    len - 1
                } else {
                    app.selected_transfer_index - 1
                };
            }
        }
        KeyCode::Down | KeyCode::Char('j') => {
            if len > 0 {
                app.selected_transfer_index = (app.selected_transfer_index + 1) % len;
            }
        }
        KeyCode::Home => {
            app.selected_transfer_index = 0;
        }
        KeyCode::End => {
            app.selected_transfer_index = len.saturating_sub(1);
        }
        KeyCode::Enter => {
            app.activate_selected_activity_row();
        }
        KeyCode::Char('b') | KeyCode::Char('B') | KeyCode::Char('d') | KeyCode::Char('D') => {
            app.open_activity_inspector();
        }
        KeyCode::Char('r') | KeyCode::Char('R') => {
            app.refresh_activity_transfers_async();
            app.status_message = Some("Refreshing activity…".to_string());
        }
        KeyCode::Esc => {
            app.navigate_to(Screen::Hub);
        }
        KeyCode::Char('q') | KeyCode::Char('Q') => {
            app.running = false;
        }
        _ => {}
    }
}

fn handle_tune_key(app: &mut AppState, key: KeyEvent) {
    match key.code {
        KeyCode::Char('m') | KeyCode::Char('M') => {
            let idx = BENCHMARK_SIZES
                .iter()
                .position(|&s| s == app.benchmark_size_mb)
                .unwrap_or(1);
            app.benchmark_size_mb = BENCHMARK_SIZES[(idx + 1) % BENCHMARK_SIZES.len()];
        }
        KeyCode::Char('p') | KeyCode::Char('P') => {
            app.edit_buffer = app.peer_address_input.clone();
            app.input_target = InputTarget::TunePeerAddress;
        }
        KeyCode::Char('c') | KeyCode::Char('C') => {
            app.run_calibration_action();
        }
        KeyCode::Char('x') | KeyCode::Char('X') => {
            app.cancel_calibration_action();
        }
        KeyCode::Char('b') | KeyCode::Char('B') | KeyCode::Enter => {
            app.run_benchmark_action();
        }
        KeyCode::Delete | KeyCode::Backspace if !app.is_calibrating && !app.is_benchmarking => {
            app.clear_calibration_action();
        }
        KeyCode::Esc => {
            if app.is_calibrating {
                app.cancel_calibration_action();
            } else if app.calibration_result.is_some() || app.benchmark_result.is_some() {
                app.calibration_result = None;
                app.benchmark_result = None;
            } else {
                app.navigate_to(Screen::Hub);
            }
        }
        KeyCode::Char('q') | KeyCode::Char('Q') => {
            app.running = false;
        }
        _ => {}
    }
}

fn handle_settings_key(app: &mut AppState, key: KeyEvent) {
    let total = SettingsField::ALL.len();
    match key.code {
        KeyCode::Up | KeyCode::Char('k') => {
            app.settings_index = if app.settings_index == 0 {
                total - 1
            } else {
                app.settings_index - 1
            };
        }
        KeyCode::Down | KeyCode::Char('j') => {
            app.settings_index = (app.settings_index + 1) % total;
        }
        KeyCode::Enter | KeyCode::Char(' ') => {
            app.activate_current_setting();
        }
        KeyCode::Esc => {
            app.navigate_to(Screen::Hub);
        }
        KeyCode::Char('q') | KeyCode::Char('Q') => {
            app.running = false;
        }
        _ => {}
    }
}

/// Handles terminal bracketed paste (`Event::Paste`).
pub fn handle_paste_event(app: &mut AppState, text: &str) {
    if app.is_editing() {
        let clean: String = text
            .chars()
            .filter(|c| *c != '\r' && *c != '\n')
            .collect();
        app.edit_buffer.push_str(&clean);
        return;
    }

    if app.current_screen != Screen::Hub && app.current_screen != Screen::FileBrowser {
        return;
    }

    let parsed = parse_pasted_paths(text);
    if parsed.is_empty() {
        return;
    }

    let valid: Vec<PathBuf> = parsed
        .into_iter()
        .filter(|p| p.is_file() || p.is_dir())
        .collect();

    if valid.is_empty() {
        app.status_message = Some("Pasted text did not match any existing files".to_string());
        return;
    }

    let added = app.enqueue_paths(&valid);
    if added > 0 {
        app.completed_verdict = None;
        if app.current_screen == Screen::FileBrowser {
            app.navigate_to(Screen::Hub);
        }
        app.status_message = Some(format!("Added {} file(s) from paste to queue", added));
    } else {
        app.status_message = Some("Pasted file(s) already in queue".to_string());
    }
}

/// Parses pasted/drag-and-dropped file paths from quotes, newlines, backslash-escapes, and `file://` URIs.
pub fn parse_pasted_paths(raw: &str) -> Vec<PathBuf> {
    let mut results = Vec::new();
    for line in raw.lines() {
        let trimmed = line.trim().trim_matches('\0');
        if trimmed.is_empty() {
            continue;
        }

        // First check if the entire line itself represents a single path (e.g. unquoted path with spaces)
        let whole_candidate = normalize_path_token(trimmed);
        if Path::new(&whole_candidate).exists() {
            let p = expand_tilde(&whole_candidate);
            if !results.contains(&p) {
                results.push(p);
            }
            continue;
        }

        // Otherwise split shell-style tokens (supporting '...', "...", and `\ ` escapes)
        let tokens = split_shell_tokens(trimmed);
        for tok in tokens {
            let normalized = normalize_path_token(&tok);
            if normalized.is_empty() {
                continue;
            }
            let p = expand_tilde(&normalized);
            if !results.contains(&p) {
                results.push(p);
            }
        }
    }
    results
}

fn normalize_path_token(token: &str) -> String {
    let mut s = token.trim().to_string();
    if (s.starts_with('\'') && s.ends_with('\'') && s.len() >= 2)
        || (s.starts_with('"') && s.ends_with('"') && s.len() >= 2)
    {
        s = s[1..s.len() - 1].to_string();
    }
    if let Some(decoded) = decode_file_uri(&s) {
        s = decoded;
    }
    s
}

fn decode_file_uri(raw: &str) -> Option<String> {
    let rest = raw
        .strip_prefix("file://localhost")
        .or_else(|| raw.strip_prefix("file://"))?;
    let mut bytes = Vec::with_capacity(rest.len());
    let raw_bytes = rest.as_bytes();
    let mut i = 0;
    while i < raw_bytes.len() {
        if raw_bytes[i] == b'%' && i + 2 < raw_bytes.len() {
            if let Ok(hex) = std::str::from_utf8(&raw_bytes[i + 1..i + 3]) {
                if let Ok(val) = u8::from_str_radix(hex, 16) {
                    bytes.push(val);
                    i += 3;
                    continue;
                }
            }
        }
        bytes.push(raw_bytes[i]);
        i += 1;
    }
    let decoded = String::from_utf8(bytes).ok()?;
    #[cfg(windows)]
    {
        if decoded.starts_with('/') && decoded.as_bytes().get(2) == Some(&b':') {
            return Some(decoded[1..].to_string());
        }
    }
    Some(decoded)
}

fn split_shell_tokens(input: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut in_single = false;
    let mut in_double = false;
    let mut chars = input.chars().peekable();

    while let Some(c) = chars.next() {
        if in_single {
            if c == '\'' {
                in_single = false;
            } else {
                current.push(c);
            }
        } else if in_double {
            if c == '"' {
                in_double = false;
            } else if c == '\\' {
                if let Some(&next) = chars.peek() {
                    if next == '"' || next == '\\' {
                        current.push(chars.next().unwrap());
                    } else {
                        current.push(c);
                    }
                } else {
                    current.push(c);
                }
            } else {
                current.push(c);
            }
        } else {
            match c {
                '\'' => in_single = true,
                '"' => in_double = true,
                '\\' => {
                    if let Some(&next) = chars.peek() {
                        if next == ' ' || next == '\'' || next == '"' || next == '\\' {
                            current.push(chars.next().unwrap());
                        } else {
                            current.push(c);
                        }
                    } else {
                        current.push(c);
                    }
                }
                c if c.is_whitespace() => {
                    if !current.is_empty() {
                        tokens.push(std::mem::take(&mut current));
                    }
                }
                _ => current.push(c),
            }
        }
    }
    if !current.is_empty() {
        tokens.push(current);
    }
    tokens
}

#[cfg(test)]
mod tests {
    use super::*;
    use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyEventState, KeyModifiers};
    use turbotransfer_core::manifest::TransferRole;
    use turbotransfer_core::transfer::TransferSummary;
    use uuid::Uuid;

    fn make_press_event(code: KeyCode) -> KeyEvent {
        KeyEvent {
            code,
            modifiers: KeyModifiers::empty(),
            kind: KeyEventKind::Press,
            state: KeyEventState::empty(),
        }
    }

    #[test]
    fn test_four_tab_navigation_and_overlay_guards() {
        let mut app = AppState::new();
        assert_eq!(app.current_screen, Screen::Hub);

        handle_key_event(&mut app, make_press_event(KeyCode::Char('2')));
        assert_eq!(app.current_screen, Screen::Activity);

        handle_key_event(&mut app, make_press_event(KeyCode::Char('3')));
        assert_eq!(app.current_screen, Screen::Tune);

        handle_key_event(&mut app, make_press_event(KeyCode::Char('4')));
        assert_eq!(app.current_screen, Screen::Settings);

        handle_key_event(&mut app, make_press_event(KeyCode::Char('1')));
        assert_eq!(app.current_screen, Screen::Hub);

        // Open TransportSelector overlay: '2' selects Combined instead of navigating to Activity
        handle_key_event(&mut app, make_press_event(KeyCode::Char('t')));
        assert_eq!(app.hub_overlay, HubOverlay::TransportSelector);
        handle_key_event(&mut app, make_press_event(KeyCode::Char('2')));
        assert_eq!(app.current_screen, Screen::Hub);
        assert_eq!(app.hub_overlay, HubOverlay::None);
        assert_eq!(app.selected_transport_index, 1);
    }

    #[test]
    fn test_activity_row_cursor_bounds_with_keys() {
        let mut app = AppState::new();
        app.current_screen = Screen::Activity;
        app.cached_transfers = vec![
            TransferSummary {
                transfer_id: Uuid::new_v4(),
                file_name: "alpha.bin".to_string(),
                file_size: 100,
                status: TransferStatus::Paused,
                role: TransferRole::Sender,
                peer_name: None,
            },
            TransferSummary {
                transfer_id: Uuid::new_v4(),
                file_name: "beta.bin".to_string(),
                file_size: 200,
                status: TransferStatus::Completed,
                role: TransferRole::Receiver,
                peer_name: None,
            },
        ];

        assert_eq!(app.selected_transfer_index, 0);
        handle_key_event(&mut app, make_press_event(KeyCode::Down));
        assert_eq!(app.selected_transfer_index, 1);
        handle_key_event(&mut app, make_press_event(KeyCode::Down));
        assert_eq!(app.selected_transfer_index, 0);
        handle_key_event(&mut app, make_press_event(KeyCode::Up));
        assert_eq!(app.selected_transfer_index, 1);

        // Switch to Resumable (only 1 item), cursor clamps cleanly to 0
        handle_key_event(&mut app, make_press_event(KeyCode::Tab));
        assert_eq!(app.activity_tab, crate::app::ActivityTab::Resumable);
        assert_eq!(app.selected_transfer_index, 0);
    }

    #[test]
    fn test_parse_pasted_paths_variants() {
        let dir = tempfile::tempdir().unwrap();
        let f1 = dir.path().join("hello world.txt");
        let f2 = dir.path().join("archive.tar.gz");
        std::fs::write(&f1, b"abc").unwrap();
        std::fs::write(&f2, b"def").unwrap();

        // Quoted + escaped + file:// URI + newline separated
        let payload = format!(
            "'{}' \"{}\"\nfile://{}\n{}\\ ",
            f1.display(),
            f2.display(),
            f1.to_string_lossy().replace(' ', "%20"),
            f2.display()
        );
        let parsed = parse_pasted_paths(&payload);
        assert!(parsed.contains(&f1));
        assert!(parsed.contains(&f2));

        // Unquoted single path with spaces existing on disk
        let single = parse_pasted_paths(&format!("{}\n", f1.display()));
        assert_eq!(single, vec![f1.clone()]);

        // Paste onto Hub populates send_queue
        let mut app = AppState::new();
        handle_paste_event(&mut app, &format!("'{}' '{}'", f1.display(), f2.display()));
        assert_eq!(app.send_queue.len(), 2);
        assert!(app.send_queue.contains(&f1));
        assert!(app.send_queue.contains(&f2));
    }

    #[test]
    fn test_file_browser_key_navigation() {
        let temp_dir = tempfile::tempdir().unwrap();
        let sub1 = temp_dir.path().join("sub1");
        let sub2 = temp_dir.path().join("sub2");
        let file1 = temp_dir.path().join("file.txt");
        std::fs::create_dir(&sub1).unwrap();
        std::fs::create_dir(&sub2).unwrap();
        std::fs::write(&file1, b"hello").unwrap();

        let mut app = AppState::new();
        app.browser_current_dir = temp_dir.path().to_path_buf();
        app.refresh_browser_entries();
        app.current_screen = Screen::FileBrowser;

        assert_eq!(app.browser_selected_index, 0);

        handle_key_event(&mut app, make_press_event(KeyCode::Down));
        assert_eq!(app.browser_selected_index, 1);

        handle_key_event(&mut app, make_press_event(KeyCode::Down));
        assert_eq!(app.browser_selected_index, 2);

        handle_key_event(&mut app, make_press_event(KeyCode::Up));
        assert_eq!(app.browser_selected_index, 1);

        handle_key_event(&mut app, make_press_event(KeyCode::End));
        assert_eq!(app.browser_selected_index, 3);

        handle_key_event(&mut app, make_press_event(KeyCode::Home));
        assert_eq!(app.browser_selected_index, 0);

        app.browser_selected_index = 1;
        let sub_name = app.browser_entries[0]
            .file_name()
            .unwrap()
            .to_str()
            .unwrap()
            .to_string();
        handle_key_event(&mut app, make_press_event(KeyCode::Enter));

        assert_eq!(
            app.browser_current_dir
                .file_name()
                .unwrap()
                .to_str()
                .unwrap(),
            sub_name
        );
        assert_eq!(app.browser_selected_index, 0);

        handle_key_event(&mut app, make_press_event(KeyCode::Enter));
        assert_eq!(
            app.browser_current_dir.file_name().unwrap(),
            temp_dir.path().file_name().unwrap()
        );
    }

    #[test]
    fn test_settings_inline_edit_cycle_and_cancel() {
        let dir = tempfile::tempdir().unwrap();
        let settings_path = dir.path().join("settings.json");

        let mut app = AppState::new();
        app.settings_path_override = Some(settings_path.clone());
        app.current_screen = Screen::Settings;
        app.settings_index = 0; // Device Name

        // Enter edit mode, type new name, Esc cancels without saving
        handle_key_event(&mut app, make_press_event(KeyCode::Enter));
        assert!(app.is_editing());
        let original_name = app.settings.device_name.clone();
        handle_key_event(&mut app, make_press_event(KeyCode::Char('Z')));
        handle_key_event(&mut app, make_press_event(KeyCode::Esc));
        assert!(!app.is_editing());
        assert_eq!(app.settings.device_name, original_name);

        // Edit and confirm new Device Name
        handle_key_event(&mut app, make_press_event(KeyCode::Enter));
        app.edit_buffer = "Nitro5-TUI".to_string();
        handle_key_event(&mut app, make_press_event(KeyCode::Enter));
        assert!(!app.is_editing());
        assert_eq!(app.settings.device_name, "Nitro5-TUI");
        assert_eq!(
            turbotransfer_core::transfer::api::get_local_device_name(),
            "Nitro5-TUI"
        );

        // Cycle Poll Interval (index 4): 250 -> 500 -> 150
        app.settings_index = 4;
        app.settings.poll_interval_ms = 250;
        handle_key_event(&mut app, make_press_event(KeyCode::Enter));
        assert_eq!(app.settings.poll_interval_ms, 500);
        handle_key_event(&mut app, make_press_event(KeyCode::Enter));
        assert_eq!(app.settings.poll_interval_ms, 150);

        let reloaded = crate::config::TurboSettings::load_from_path(&settings_path).unwrap();
        assert_eq!(reloaded.device_name, "Nitro5-TUI");
        assert_eq!(reloaded.poll_interval_ms, 150);
    }
}
