use std::io::{self, Read};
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
        Ok(Command::Hook { harness, event }) => run_hook(harness, event),
        Ok(Command::Notify { kind, source }) => send_alert(kind, source, false),
        Ok(Command::Test(color)) => send_test(color.as_deref().unwrap_or(CONNECTION_TEST_HEX)),
        Ok(Command::Gui) => match huskynext::app::run() {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("Failed to open the interface: {error}");
                ExitCode::FAILURE
            }
        },
        Err(message) => {
            if args.first().is_some_and(|arg| arg == "--hook") {
                // Hook invocations are machine-to-machine: stay silent and
                // never fail the calling harness on argument errors.
                return ExitCode::SUCCESS;
            }
            eprintln!("{message}");
            eprintln!();
            print_help();
            ExitCode::from(2)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HookEvent {
    Alert(AlertKind),
    AntigravityStop,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Command {
    Gui,
    List,
    Hook {
        harness: Harness,
        event: HookEvent,
    },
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

    if let Some(index) = args.iter().position(|arg| arg == "--hook") {
        let Some(raw_harness) = args.get(index + 1).filter(|value| !value.starts_with('-')) else {
            return Err(
                "Missing harness. Use opencode, antigravity, claude-code, codex, or cursor."
                    .to_string(),
            );
        };
        let harness = Harness::from_name(raw_harness).ok_or_else(|| {
            format!(
                "Unknown harness: {raw_harness}. Use opencode, antigravity, claude-code, codex, or cursor."
            )
        })?;
        let Some(raw_event) = args.get(index + 2).filter(|value| !value.starts_with('-')) else {
            return Err("Missing hook event. Use an alert kind or stop.".to_string());
        };
        let event = parse_hook_event(harness, raw_event)?;
        return Ok(Command::Hook { harness, event });
    }

    if let Some(index) = args.iter().position(|arg| arg == "--notify") {
        let Some(value) = args.get(index + 1).filter(|value| !value.starts_with('-')) else {
            return Err("Missing alert kind. Use complete, attention, or error.".to_string());
        };
        let kind = AlertKind::from_name(value).ok_or_else(|| {
            format!("Unknown alert kind: {value}. Use complete, attention, or error.")
        })?;

        let from_index = args
            .iter()
            .position(|arg| arg == "--from" || arg.starts_with("--from="));
        let source = match from_index {
            Some(index) if args[index] == "--from" => {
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
            Some(index) => {
                let raw = args[index].strip_prefix("--from=").unwrap_or_default();
                if raw.is_empty() {
                    return Err(
                        "Missing harness. Use opencode, antigravity, claude-code, codex, or cursor."
                            .to_string(),
                    );
                }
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

fn parse_hook_event(harness: Harness, raw: &str) -> Result<HookEvent, String> {
    if harness == Harness::Antigravity {
        return match raw.trim().to_ascii_lowercase().as_str() {
            "attention" => Ok(HookEvent::Alert(AlertKind::Attention)),
            "stop" => Ok(HookEvent::AntigravityStop),
            _ => Err(format!(
                "Unknown Antigravity hook event: {raw}. Use attention or stop."
            )),
        };
    }

    let normalized = raw.trim().to_ascii_lowercase();
    let kind = if harness == Harness::Cursor && normalized == "stop" {
        Some(AlertKind::Complete)
    } else {
        AlertKind::from_name(raw)
    };
    kind.map(HookEvent::Alert)
        .ok_or_else(|| format!("Unknown alert kind: {raw}. Use complete, attention, or error."))
}

fn read_hook_stdin() -> String {
    let mut payload = String::new();
    let _ = io::stdin().read_to_string(&mut payload);
    payload
}

fn json_lookup<'a>(value: &'a serde_json::Value, key: &str) -> Option<&'a serde_json::Value> {
    match value {
        serde_json::Value::Object(map) => map
            .get(key)
            .or_else(|| map.values().find_map(|nested| json_lookup(nested, key))),
        serde_json::Value::Array(items) => items.iter().find_map(|nested| json_lookup(nested, key)),
        _ => None,
    }
}

fn antigravity_stop_kind(payload: &str) -> Option<AlertKind> {
    let value: serde_json::Value = serde_json::from_str(payload).ok()?;
    if json_lookup(&value, "terminationReason").and_then(|v| v.as_str()) == Some("ERROR") {
        Some(AlertKind::Error)
    } else if json_lookup(&value, "fullyIdle").and_then(|v| v.as_bool()) == Some(true) {
        Some(AlertKind::Complete)
    } else {
        None
    }
}

fn run_hook(harness: Harness, event: HookEvent) -> ExitCode {
    match (harness, event) {
        (Harness::Antigravity, HookEvent::AntigravityStop) => {
            let payload = read_hook_stdin();
            if let Some(kind) = antigravity_stop_kind(&payload) {
                let _ = send_alert(kind, Some(harness), true);
            }
            println!("{{\"decision\":\"stop\"}}");
        }
        (Harness::Antigravity, HookEvent::Alert(kind)) => {
            let _ = read_hook_stdin();
            let _ = send_alert(kind, Some(harness), true);
            println!("{{}}");
        }
        (Harness::Cursor, HookEvent::Alert(kind)) => {
            let _ = read_hook_stdin();
            let _ = send_alert(kind, Some(harness), true);
            println!("{{}}");
        }
        (_, HookEvent::Alert(kind)) => {
            let _ = send_alert(kind, Some(harness), true);
        }
        (_, HookEvent::AntigravityStop) => {}
    }
    ExitCode::SUCCESS
}

fn send_alert(kind: AlertKind, source: Option<Harness>, quiet: bool) -> ExitCode {
    let loaded = config::load();
    if let Some(warning) = &loaded.warning
        && !quiet
    {
        eprintln!("{warning}");
    }

    let settings = loaded.config.notify_settings();
    if !settings.allows(source) {
        if !quiet {
            let reason = match source {
                Some(harness) if settings.enabled => {
                    format!("{harness} notifications are disabled")
                }
                _ => "notifications are disabled".to_string(),
            };
            println!("Alert {kind} ignored: {reason}.");
        }
        return ExitCode::SUCCESS;
    }

    let base = loaded.config.keyboard_state();
    let Some(pattern) = alert_pattern(kind, base, settings) else {
        if !quiet {
            println!("Alert {kind} ignored: the lighting effect is not Static.");
        }
        return ExitCode::SUCCESS;
    };

    let candidates = match device::discover() {
        Ok(candidates) => candidates,
        Err(error) => {
            if !quiet {
                eprintln!("Failed to enumerate devices: {error}");
            }
            return ExitCode::FAILURE;
        }
    };

    let saved = loaded.config.device();

    let candidate = match device::select_for_test(&candidates, saved) {
        Ok(candidate) => candidate,
        Err(error) => {
            if !quiet {
                eprintln!("{error}");
                if let Some(hint) = error.user_hint() {
                    eprintln!();
                    eprintln!("{hint}");
                }
            }
            return ExitCode::FAILURE;
        }
    };

    let mut last_sent: Option<KeyboardState> = None;
    for step in &pattern {
        if let Err(error) = device::write_to_candidate(candidate, &step.state.report()) {
            if !quiet {
                eprintln!("{error}");
                if let Some(hint) = error.user_hint() {
                    eprintln!();
                    eprintln!("{hint}");
                }
            }
            if last_sent != Some(base) {
                let _ = device::write_to_candidate(candidate, &base.report());
            }
            return ExitCode::FAILURE;
        }
        last_sent = Some(step.state);
        if !step.hold.is_zero() {
            std::thread::sleep(step.hold);
        }
    }

    if !quiet {
        println!(
            "Alert {kind} sent to {} ({}): {} reports, previous lighting restored.",
            candidate.display_name(),
            candidate.ids(),
            pattern.len()
        );
    }
    ExitCode::SUCCESS
}

fn print_help() {
    println!(
        "HuskyNext {version}

Usage:
  huskynext                 Opens the iced graphical interface
  huskynext --list          Lists detected HID devices
  huskynext --hook HARNESS EVENT
                            Internal hook handler used by the harness integrations
  huskynext --notify KIND [--from HARNESS]
                            Flashes two quick alerts (complete, attention, error) while the effect is Static, then restores the previous lighting
  huskynext --test [HEX]    Sends a static color at 100% (default 8835E9)
  huskynext --version       Shows the version
  huskynext --help          Shows this help

Examples:
  huskynext --notify complete
  huskynext --test 00FF88
  huskynext --list

With --test, --notify, or --hook, the device saved in ~/.huskynext/config.json is used.
Alerts carrying a harness source only play when that harness is enabled on the Notifications page.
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
        assert_eq!(
            parse_args(&args(&["--notify", "complete", "--from=opencode"])),
            Ok(Command::Notify {
                kind: AlertKind::Complete,
                source: Some(Harness::OpenCode),
            })
        );
        assert_eq!(
            parse_args(&args(&[
                "--notify",
                "complete",
                "--from=opencode",
                "--from",
                "cursor"
            ])),
            Ok(Command::Notify {
                kind: AlertKind::Complete,
                source: Some(Harness::OpenCode),
            })
        );
        assert_eq!(
            parse_args(&args(&[
                "--notify",
                "complete",
                "--from",
                "cursor",
                "--from=opencode"
            ])),
            Ok(Command::Notify {
                kind: AlertKind::Complete,
                source: Some(Harness::Cursor),
            })
        );
        assert_eq!(
            parse_args(&args(&[
                "--notify",
                "complete",
                "--from=opencode",
                "--from"
            ])),
            Ok(Command::Notify {
                kind: AlertKind::Complete,
                source: Some(Harness::OpenCode),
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

    #[test]
    fn parse_args_hook_accepts_alert_and_special_events() {
        assert_eq!(
            parse_args(&args(&["--hook", "claude-code", "attention"])),
            Ok(Command::Hook {
                harness: Harness::ClaudeCode,
                event: HookEvent::Alert(AlertKind::Attention),
            })
        );
        assert_eq!(
            parse_args(&args(&["--hook", "cursor", "stop"])),
            Ok(Command::Hook {
                harness: Harness::Cursor,
                event: HookEvent::Alert(AlertKind::Complete),
            })
        );
        assert_eq!(
            parse_args(&args(&["--hook", "antigravity", "stop"])),
            Ok(Command::Hook {
                harness: Harness::Antigravity,
                event: HookEvent::AntigravityStop,
            })
        );
        assert_eq!(
            parse_args(&args(&["--hook", "opencode", "error"])),
            Ok(Command::Hook {
                harness: Harness::OpenCode,
                event: HookEvent::Alert(AlertKind::Error),
            })
        );
        assert_eq!(
            parse_args(&args(&[
                "--hook",
                "codex",
                "complete",
                "{\"type\":\"agent-turn-complete\"}"
            ])),
            Ok(Command::Hook {
                harness: Harness::Codex,
                event: HookEvent::Alert(AlertKind::Complete),
            })
        );
    }

    #[test]
    fn parse_args_hook_rejects_missing_or_unknown_values() {
        assert_eq!(
            parse_args(&args(&["--hook"])),
            Err(
                "Missing harness. Use opencode, antigravity, claude-code, codex, or cursor."
                    .to_string()
            )
        );
        assert_eq!(
            parse_args(&args(&["--hook", "claude-code"])),
            Err("Missing hook event. Use an alert kind or stop.".to_string())
        );
        assert_eq!(
            parse_args(&args(&["--hook", "antigravity", "bogus"])),
            Err("Unknown Antigravity hook event: bogus. Use attention or stop.".to_string())
        );
        assert_eq!(
            parse_args(&args(&["--hook", "claude-code", "bogus"])),
            Err("Unknown alert kind: bogus. Use complete, attention, or error.".to_string())
        );
    }

    #[test]
    fn parse_args_hook_wins_over_notify_and_test() {
        assert_eq!(
            parse_args(&args(&[
                "--test", "FF0000", "--notify", "error", "--hook", "codex", "complete"
            ])),
            Ok(Command::Hook {
                harness: Harness::Codex,
                event: HookEvent::Alert(AlertKind::Complete),
            })
        );
    }

    #[test]
    fn antigravity_stop_maps_termination_reason_and_idle_state() {
        assert_eq!(
            antigravity_stop_kind(r#"{"terminationReason":"ERROR"}"#),
            Some(AlertKind::Error)
        );
        assert_eq!(
            antigravity_stop_kind(r#"{"terminationReason":"COMPLETED"}"#),
            None
        );
        assert_eq!(
            antigravity_stop_kind(r#"{"fullyIdle":true}"#),
            Some(AlertKind::Complete)
        );
        assert_eq!(
            antigravity_stop_kind(r#"{"state":{"terminationReason":"ERROR"}}"#),
            Some(AlertKind::Error)
        );
        assert_eq!(
            antigravity_stop_kind(r#"{"state":{"fullyIdle":true}}"#),
            Some(AlertKind::Complete)
        );
        assert_eq!(antigravity_stop_kind(r#"{"fullyIdle":false}"#), None);
        assert_eq!(antigravity_stop_kind("not json"), None);
        assert_eq!(antigravity_stop_kind(""), None);
    }
}
