pub mod app;
pub mod config;
pub mod events;
pub mod telemetry;
pub mod ui;

use crossterm::{
    event::{self, DisableBracketedPaste, EnableBracketedPaste, Event},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{backend::CrosstermBackend, Terminal};
use std::io::stdout;
use std::path::PathBuf;
use std::time::{Duration, Instant};
use turbotransfer_core::transfer::leave_receive_mode;

use app::AppState;
use config::expand_tilde;
use events::{handle_key_event, handle_paste_event};
use ui::render_ui;

#[derive(Debug, Default, PartialEq, Eq)]
pub struct CliOptions {
    pub show_help: bool,
    pub show_version: bool,
    pub start_in_receive: bool,
    pub positional_paths: Vec<PathBuf>,
}

/// Parses CLI flags and positional file/directory arguments (`args` starting with binary name).
pub fn parse_cli_args(args: &[String]) -> CliOptions {
    let mut opts = CliOptions::default();
    let mut literal_only = false;

    for arg in args.iter().skip(1) {
        if literal_only {
            opts.positional_paths.push(expand_tilde(arg));
            continue;
        }
        match arg.as_str() {
            "--" => literal_only = true,
            "-h" | "--help" => opts.show_help = true,
            "-v" | "--version" => opts.show_version = true,
            "-r" | "--receive" => opts.start_in_receive = true,
            _ if arg.starts_with('-') => {}
            _ => opts.positional_paths.push(expand_tilde(arg)),
        }
    }

    opts
}

/// Centralized cleanup to guarantee rollback of terminal state and receiver state upon exit.
fn perform_cleanup() {
    let _ = disable_raw_mode();
    let _ = execute!(
        stdout(),
        DisableBracketedPaste,
        LeaveAlternateScreen,
        crossterm::cursor::Show
    );
    let had_listeners = leave_receive_mode(None);
    #[cfg(not(target_os = "android"))]
    {
        if !had_listeners {
            turbotransfer_core::transport::UsbTransport::cleanup_all_default_adb_tunnels(None);
        }
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let default_panic = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        perform_cleanup();
        default_panic(info);
    }));

    tokio::spawn(async {
        if tokio::signal::ctrl_c().await.is_ok() {
            perform_cleanup();
            std::process::exit(0);
        }
    });

    let args: Vec<String> = std::env::args().collect();
    let cli = parse_cli_args(&args);

    if cli.show_help {
        println!(
            "TurboTransfer TUI v{}\n\nUSAGE:\n    turbotransfer-tui [OPTIONS] [PATHS...]\n\nARGS:\n    [PATHS...]       Files or directories to pre-queue in Hub\n\nOPTIONS:\n    -r, --receive    Launch Hub armed in receive mode (0.0.0.0:9876)\n    -h, --help       Print help information\n    -v, --version    Print version information",
            env!("CARGO_PKG_VERSION")
        );
        return Ok(());
    }
    if cli.show_version {
        println!("turbotransfer-tui {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }

    // 1. Initialize Terminal immediately (<1ms) with Bracketed Paste
    enable_raw_mode()?;
    let mut stdout = stdout();
    execute!(stdout, EnterAlternateScreen, EnableBracketedPaste)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    // 2. Initialize App State
    let mut app = AppState::new();
    if !cli.positional_paths.is_empty() {
        let valid: Vec<PathBuf> = cli
            .positional_paths
            .iter()
            .filter(|p| p.is_file() || p.is_dir())
            .cloned()
            .collect();
        let added = app.enqueue_paths(&valid);
        if added > 0 {
            app.status_message = Some(format!("Queued {} file(s) from CLI", added));
        } else {
            app.status_message = Some("No valid CLI file paths found".to_string());
        }
    }
    if cli.start_in_receive {
        app.start_receive_mode();
    }

    let mut last_tick = Instant::now();
    let mut last_key_time = Instant::now();
    let mut last_key_code: Option<crossterm::event::KeyCode> = None;
    let mut last_key_modifiers: Option<crossterm::event::KeyModifiers> = None;

    // 3. Main Event & Render Loop (zero blocking I/O)
    while app.running {
        terminal.draw(|f| render_ui(f, &app))?;

        let tick_rate = Duration::from_millis(app.settings.poll_interval_ms.max(50));
        let timeout = tick_rate.saturating_sub(last_tick.elapsed());
        if event::poll(timeout)? {
            while event::poll(Duration::from_millis(0))? {
                match event::read()? {
                    Event::Key(key) => {
                        if key.kind == crossterm::event::KeyEventKind::Press {
                            let now = Instant::now();
                            let is_duplicate = match (last_key_code, last_key_modifiers) {
                                (Some(code), Some(mods)) => {
                                    code == key.code
                                        && mods == key.modifiers
                                        && now.duration_since(last_key_time)
                                            < Duration::from_millis(50)
                                }
                                _ => false,
                            };

                            if !is_duplicate {
                                last_key_time = now;
                                last_key_code = Some(key.code);
                                last_key_modifiers = Some(key.modifiers);
                                handle_key_event(&mut app, key);
                                break;
                            }
                        }
                    }
                    Event::Paste(pasted) => {
                        handle_paste_event(&mut app, &pasted);
                        break;
                    }
                    Event::Resize(_, _) => {
                        break;
                    }
                    _ => {}
                }
            }
        }

        if last_tick.elapsed() >= tick_rate {
            app.poll_active_progress();
            last_tick = Instant::now();
        }
    }

    // 4. Clean Terminal Restoration & State Rollback
    perform_cleanup();
    std::process::exit(0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_cli_args_positional_and_flags() {
        let args = vec![
            "turbotransfer-tui".to_string(),
            "-r".to_string(),
            "/tmp/alpha.bin".to_string(),
            "--".to_string(),
            "-weird-filename.txt".to_string(),
        ];
        let parsed = parse_cli_args(&args);
        assert!(parsed.start_in_receive);
        assert!(!parsed.show_help);
        assert!(!parsed.show_version);
        assert_eq!(
            parsed.positional_paths,
            vec![
                PathBuf::from("/tmp/alpha.bin"),
                PathBuf::from("-weird-filename.txt"),
            ]
        );
    }

    #[test]
    fn test_parse_cli_args_help_and_version() {
        let help = parse_cli_args(&["bin".into(), "--help".into()]);
        assert!(help.show_help);
        let ver = parse_cli_args(&["bin".into(), "-v".into()]);
        assert!(ver.show_version);
    }
}
