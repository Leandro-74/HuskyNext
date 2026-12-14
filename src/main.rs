use std::process::ExitCode;

use huskynext::config;
use huskynext::device;
use huskynext::notify::{AlertKind, Harness, alert_pattern};
use huskynext::protocol::{
    CONNECTION_TEST_HEX, DEFAULT_SPEED, Effect, KeyboardState, MAX_BRIGHTNESS, Rgb,
};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();

    match parse_args(&args) {
        Ok(Command::Help) => {
            print_help();
            ExitCode::SUCCESS
        }
        Ok(Command::Version) => {
            println!("huskynext {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        Ok(Command::List) => list_devices(),
        Ok(Command::Notify { kind, source }) => send_alert(kind, source),
        Ok(Command::Test(color)) => send_test(color.as_deref().unwrap_or(CONNECTION_TEST_HEX)),
        Ok(Command::Gui) => match huskynext::app::run() {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("Failed to open the interface: {error}");
                ExitCode::FAILURE
            }
        },
        Err(message) => {
            eprintln!("{message}");
            eprintln!();
            print_help();
            ExitCode::from(2)
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Command {
    Gui,
    List,
    Notify {
        kind: AlertKind,
        source: Option<Harness>,
    },
    Test(Option<String>),
    Help,
    Version,
}

fn parse_args(args: &[String]) -> Result<Command, String> {
    if args.iter().any(|arg| arg == "--help" || arg == "-h") {
        return Ok(Command::Help);
    }

    if args.iter().any(|arg| arg == "--version" || arg == "-V") {
        return Ok(Command::Version);
    }

    if args.iter().any(|arg| arg == "--list") {
        return Ok(Command::List);
    }

    if let Some(index) = args.iter().position(|arg| arg == "--notify") {
        let Some(value) = args.get(index + 1).filter(|value| !value.starts_with('-')) else {
            return Err("Missing alert kind. Use complete, attention, or error.".to_string());
        };
        let kind = AlertKind::from_name(value).ok_or_else(|| {
            format!("Unknown alert kind: {value}. Use complete, attention, or error.")
        })?;

        let source = match args.iter().position(|arg| arg == "--from") {
            Some(index) => {
                let Some(raw) = args.get(index + 1).filter(|value| !value.starts_with('-')) else {
                    return Err(
                        "Missing harness. Use opencode, antigravity, claude-code, codex, or cursor."
                            .to_string(),
                    );
                };
                Some(Harness::from_name(raw).ok_or_else(|| {
                    format!(
                        "Unknown harness: {raw}. Use opencode, antigravity, claude-code, codex, or cursor."
                    )
                })?)
            }
            None => None,
        };

        return Ok(Command::Notify { kind, source });
    }

    if let Some(index) = args.iter().position(|arg| arg == "--test") {
        let color = args
            .get(index + 1)
            .filter(|value| !value.starts_with('-'))
            .cloned();
        return Ok(Command::Test(color));
    }

    if !args.is_empty() {
        return Err(format!("Unknown argument: {}", args.join(" ")));
    }

    Ok(Command::Gui)
}

fn list_devices() -> ExitCode {
    match device::discover() {
        Ok(candidates) => {
            if candidates.is_empty() {
                println!("No HID devices found.");
            } else {
                for (index, candidate) in candidates.iter().enumerate() {
                    println!(
                        "[{}] {} | {} | {} | {}",
                        index + 1,
                        candidate.display_name(),
                        candidate.ids(),
                        if candidate.vendor_specific {
                            "vendor-specific"
                        } else {
                            "other HID"
                        },
                        candidate.path
                    );
                }
            }
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("Failed to enumerate devices: {error}");
            ExitCode::FAILURE
        }
    }
}

fn send_test(color: &str) -> ExitCode {
    let color = match Rgb::from_hex(color) {
        Ok(color) => color,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::from(2);
        }
    };

    let candidates = match device::discover() {
        Ok(candidates) => candidates,
        Err(error) => {
            eprintln!("Failed to enumerate devices: {error}");
            return ExitCode::FAILURE;
        }
    };

    let loaded = config::load();
    if let Some(warning) = &loaded.warning {
        eprintln!("{warning}");
    }
    let saved = loaded.config.device();

    let candidate = match device::select_for_test(&candidates, saved) {
        Ok(candidate) => candidate,
        Err(error) => {
            eprintln!("{error}");
            if let Some(hint) = error.user_hint() {
                eprintln!();
                eprintln!("{hint}");
            }
            return ExitCode::FAILURE;
        }
    };

    let state = KeyboardState {
        effect: Effect::Static,
        brightness: MAX_BRIGHTNESS,
        speed: DEFAULT_SPEED,
        color,
    };

    match device::write_to_candidate(candidate, &state.report()) {
        Ok(sent) => {
            println!(
                "{sent} bytes sent to {} ({}) with color {}.",
                candidate.display_name(),
                candidate.ids(),
                color.to_hex()
            );
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{error}");
            if let Some(hint) = error.user_hint() {
                eprintln!();
                eprintln!("{hint}");
            }
            ExitCode::FAILURE
        }
    }
}

fn send_alert(kind: AlertKind, source: Option<Harness>) -> ExitCode {
    let loaded = config::load();
    if let Some(warning) = &loaded.warning {
        eprintln!("{warning}");
    }

    let settings = loaded.config.notify_settings();
    if !settings.allows(source) {
        let reason = match source {
            Some(harness) if settings.enabled => format!("{harness} notifications are disabled"),
            _ => "notifications are disabled".to_string(),
        };
        println!("Alert {kind} ignored: {reason}.");
        return ExitCode::SUCCESS;
    }

    let candidates = match device::discover() {
        Ok(candidates) => candidates,
        Err(error) => {
            eprintln!("Failed to enumerate devices: {error}");
            return ExitCode::FAILURE;
        }
    };

    let saved = loaded.config.device();

    let candidate = match device::select_for_test(&candidates, saved) {
        Ok(candidate) => candidate,
        Err(error) => {
            eprintln!("{error}");
            if let Some(hint) = error.user_hint() {
                eprintln!();
                eprintln!("{hint}");
            }
            return ExitCode::FAILURE;
        }
    };

    let base = loaded.config.keyboard_state();
    let pattern = alert_pattern(kind, base, settings);

    for step in &pattern {
        if let Err(error) = device::write_to_candidate(candidate, &step.state.report()) {
            eprintln!("{error}");
            if let Some(hint) = error.user_hint() {
                eprintln!();
                eprintln!("{hint}");
            }
            if step.state != base {
                let _ = device::write_to_candidate(candidate, &base.report());
            }
            return ExitCode::FAILURE;
        }
        if !step.hold.is_zero() {
            std::thread::sleep(step.hold);
        }
    }

    println!(
        "Alert {kind} sent to {} ({}): {} reports, previous lighting restored.",
        candidate.display_name(),
        candidate.ids(),
        pattern.len()
    );
    ExitCode::SUCCESS
}

fn print_help() {
    println!(
        "HuskyNext {version}

Usage:
  huskynext                 Opens the iced graphical interface
  huskynext --list          Lists detected HID devices
  huskynext --notify KIND [--from HARNESS]
                            Flashes two quick alerts (complete, attention, error), then restores the previous lighting
  huskynext --test [HEX]    Sends a static color at 100% (default 8835E9)
  huskynext --version       Shows the version
  huskynext --help          Shows this help

Examples:
  huskynext --notify complete --from opencode
  huskynext --test 00FF88
  huskynext --list

With --test or --notify, the device saved in ~/.huskynext/config.json is used.
The configuration and protocol are unofficial and may vary by firmware.",
        version = env!("CARGO_PKG_VERSION")
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| value.to_string()).collect()
    }

    #[test]
    fn parse_args_without_arguments_opens_gui() {
        assert_eq!(parse_args(&[]), Ok(Command::Gui));
    }

    #[test]
    fn parse_args_help_wins_over_everything() {
        assert_eq!(parse_args(&args(&["--help"])), Ok(Command::Help));
        assert_eq!(parse_args(&args(&["-h"])), Ok(Command::Help));
        assert_eq!(
            parse_args(&args(&["--version", "--test", "FF0000", "--help"])),
            Ok(Command::Help)
        );
    }

    #[test]
    fn parse_args_version_wins_over_list_and_test() {
        assert_eq!(parse_args(&args(&["--version"])), Ok(Command::Version));
        assert_eq!(parse_args(&args(&["-V"])), Ok(Command::Version));
        assert_eq!(
            parse_args(&args(&["--list", "--test", "FF0000", "--version"])),
            Ok(Command::Version)
        );
    }

    #[test]
    fn parse_args_list_wins_over_test() {
        assert_eq!(
            parse_args(&args(&["--test", "FF0000", "--list"])),
            Ok(Command::List)
        );
    }

    #[test]
    fn parse_args_test_accepts_optional_hex_color() {
        assert_eq!(
            parse_args(&args(&["--test", "00FF88"])),
            Ok(Command::Test(Some("00FF88".to_string())))
        );
        assert_eq!(parse_args(&args(&["--test"])), Ok(Command::Test(None)));
        assert_eq!(
            parse_args(&args(&["--test", "-x"])),
            Ok(Command::Test(None))
        );
    }

    #[test]
    fn parse_args_notify_accepts_kind_and_aliases() {
        assert_eq!(
            parse_args(&args(&["--notify", "complete"])),
            Ok(Command::Notify {
                kind: AlertKind::Complete,
                source: None,
            })
        );
        assert_eq!(
            parse_args(&args(&["--notify", "agent-turn-complete"])),
            Ok(Command::Notify {
                kind: AlertKind::Complete,
                source: None,
            })
        );
        assert_eq!(
            parse_args(&args(&["--notify", "permission_prompt"])),
            Ok(Command::Notify {
                kind: AlertKind::Attention,
                source: None,
            })
        );
    }

    #[test]
    fn parse_args_notify_accepts_harness_source() {
        assert_eq!(
            parse_args(&args(&["--notify", "complete", "--from", "opencode"])),
            Ok(Command::Notify {
                kind: AlertKind::Complete,
                source: Some(Harness::OpenCode),
            })
        );
        assert_eq!(
            parse_args(&args(&["--from", "claude-code", "--notify", "error"])),
            Ok(Command::Notify {
                kind: AlertKind::Error,
                source: Some(Harness::ClaudeCode),
            })
        );
    }

    #[test]
    fn parse_args_notify_wins_over_test() {
        assert_eq!(
            parse_args(&args(&["--test", "FF0000", "--notify", "error"])),
            Ok(Command::Notify {
                kind: AlertKind::Error,
                source: None,
            })
        );
    }

    #[test]
    fn parse_args_notify_rejects_missing_or_unknown_kind() {
        assert_eq!(
            parse_args(&args(&["--notify"])),
            Err("Missing alert kind. Use complete, attention, or error.".to_string())
        );
        assert_eq!(
            parse_args(&args(&["--notify", "bogus"])),
            Err("Unknown alert kind: bogus. Use complete, attention, or error.".to_string())
        );
        assert_eq!(
            parse_args(&args(&["--notify", "--test"])),
            Err("Missing alert kind. Use complete, attention, or error.".to_string())
        );
    }

    #[test]
    fn parse_args_notify_rejects_missing_or_unknown_harness() {
        assert_eq!(
            parse_args(&args(&["--notify", "complete", "--from"])),
            Err(
                "Missing harness. Use opencode, antigravity, claude-code, codex, or cursor."
                    .to_string()
            )
        );
        assert_eq!(
            parse_args(&args(&["--notify", "complete", "--from", "bogus"])),
            Err(
                "Unknown harness: bogus. Use opencode, antigravity, claude-code, codex, or cursor."
                    .to_string()
            )
        );
    }

    #[test]
    fn parse_args_rejects_unknown_arguments() {
        assert_eq!(
            parse_args(&args(&["--bogus"])),
            Err("Unknown argument: --bogus".to_string())
        );
    }

    #[test]
    fn parse_args_ignores_unknown_arguments_after_test() {
        assert_eq!(
            parse_args(&args(&["--test", "00FF88", "--bogus"])),
            Ok(Command::Test(Some("00FF88".to_string())))
        );
    }
}
