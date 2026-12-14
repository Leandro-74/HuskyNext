use std::time::Duration;

use crate::protocol::{CONNECTION_TEST_COLOR, Effect, KeyboardState, MAX_BRIGHTNESS, Rgb};

pub const ERROR_COLOR: Rgb = Rgb::new(0xFF, 0x00, 0x00);
pub const ATTENTION_COLOR: Rgb = Rgb::new(0xFF, 0xA5, 0x00);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlertKind {
    Complete,
    Attention,
    Error,
}

impl AlertKind {
    pub fn from_name(input: &str) -> Option<Self> {
        match input.trim().to_ascii_lowercase().as_str() {
            "complete"
            | "completed"
            | "done"
            | "finished"
            | "idle"
            | "turn-complete"
            | "agent-turn-complete"
            | "session.idle"
            | "session.execution.succeeded" => Some(Self::Complete),
            "attention" | "question" | "permission" | "permission_prompt" | "permission.asked"
            | "needs-input" | "needs_input" | "agent_needs_input" | "elicitation_dialog"
            | "form.created" => Some(Self::Attention),
            "error"
            | "failed"
            | "failure"
            | "stopfailure"
            | "session.error"
            | "session.execution.failed" => Some(Self::Error),
            _ => None,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Complete => "complete",
            Self::Attention => "attention",
            Self::Error => "error",
        }
    }
}

impl std::fmt::Display for AlertKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.label())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AlertStep {
    pub state: KeyboardState,
    pub hold: Duration,
}

pub fn alert_pattern(kind: AlertKind, base: KeyboardState) -> Vec<AlertStep> {
    let mut steps = Vec::new();

    match kind {
        AlertKind::Complete => {
            for brightness in [1, 2, 3, MAX_BRIGHTNESS, 3, 2] {
                steps.push(AlertStep {
                    state: KeyboardState {
                        effect: Effect::Static,
                        brightness,
                        speed: base.speed,
                        color: CONNECTION_TEST_COLOR,
                    },
                    hold: Duration::from_millis(220),
                });
            }
        }
        AlertKind::Attention => push_blink(&mut steps, base, ATTENTION_COLOR, 3, 250),
        AlertKind::Error => push_blink(&mut steps, base, ERROR_COLOR, 4, 180),
    }

    steps.push(AlertStep {
        state: base,
        hold: Duration::ZERO,
    });
    steps
}

fn push_blink(
    steps: &mut Vec<AlertStep>,
    base: KeyboardState,
    color: Rgb,
    cycles: usize,
    hold_ms: u64,
) {
    for _ in 0..cycles {
        steps.push(AlertStep {
            state: KeyboardState {
                effect: Effect::Static,
                brightness: MAX_BRIGHTNESS,
                speed: base.speed,
                color,
            },
            hold: Duration::from_millis(hold_ms),
        });
        steps.push(AlertStep {
            state: KeyboardState {
                effect: Effect::Off,
                brightness: MAX_BRIGHTNESS,
                speed: base.speed,
                color,
            },
            hold: Duration::from_millis(hold_ms),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::{Effect, KeyboardState, Rgb};

    fn base_state() -> KeyboardState {
        KeyboardState {
            effect: Effect::Wave,
            brightness: 2,
            speed: 3,
            color: Rgb::new(0x11, 0x22, 0x33),
        }
    }

    #[test]
    fn parses_canonical_kind_names() {
        assert_eq!(AlertKind::from_name("complete"), Some(AlertKind::Complete));
        assert_eq!(
            AlertKind::from_name("attention"),
            Some(AlertKind::Attention)
        );
        assert_eq!(AlertKind::from_name("error"), Some(AlertKind::Error));
        assert_eq!(
            AlertKind::from_name(" Complete "),
            Some(AlertKind::Complete)
        );
    }

    #[test]
    fn parses_harness_event_aliases() {
        assert_eq!(
            AlertKind::from_name("agent-turn-complete"),
            Some(AlertKind::Complete)
        );
        assert_eq!(
            AlertKind::from_name("session.execution.succeeded"),
            Some(AlertKind::Complete)
        );
        assert_eq!(
            AlertKind::from_name("permission_prompt"),
            Some(AlertKind::Attention)
        );
        assert_eq!(
            AlertKind::from_name("permission.asked"),
            Some(AlertKind::Attention)
        );
        assert_eq!(
            AlertKind::from_name("form.created"),
            Some(AlertKind::Attention)
        );
        assert_eq!(
            AlertKind::from_name("session.execution.failed"),
            Some(AlertKind::Error)
        );
    }

    #[test]
    fn rejects_unknown_kind_names() {
        assert_eq!(AlertKind::from_name(""), None);
        assert_eq!(AlertKind::from_name("bogus"), None);
        assert_eq!(AlertKind::from_name("--test"), None);
    }

    #[test]
    fn complete_pattern_ramps_brightness_and_restores_base() {
        let base = base_state();
        let pattern = alert_pattern(AlertKind::Complete, base);

        assert_eq!(pattern.last().unwrap().state, base);
        assert_eq!(pattern.last().unwrap().hold, Duration::ZERO);
        let ramp: Vec<u8> = pattern[..pattern.len() - 1]
            .iter()
            .map(|step| step.state.brightness)
            .collect();
        assert_eq!(ramp, [1, 2, 3, MAX_BRIGHTNESS, 3, 2]);
        assert!(
            pattern[..pattern.len() - 1]
                .iter()
                .all(|step| step.state.effect == Effect::Static
                    && step.state.color == CONNECTION_TEST_COLOR
                    && step.hold > Duration::ZERO)
        );
    }

    #[test]
    fn attention_and_error_patterns_blink_in_alert_colors() {
        let base = base_state();

        let attention = alert_pattern(AlertKind::Attention, base);
        assert_eq!(attention.last().unwrap().state, base);
        assert!(
            attention[..attention.len() - 1]
                .iter()
                .all(|step| step.state.color == ATTENTION_COLOR)
        );
        assert_eq!(attention[0].state.effect, Effect::Static);
        assert_eq!(attention[1].state.effect, Effect::Off);
        assert_eq!(attention[0].state.brightness, MAX_BRIGHTNESS);

        let error = alert_pattern(AlertKind::Error, base);
        assert_eq!(error.last().unwrap().state, base);
        assert!(
            error[..error.len() - 1]
                .iter()
                .all(|step| step.state.color == ERROR_COLOR)
        );
        assert!(error.len() > attention.len());
    }

    #[test]
    fn every_pattern_step_builds_a_valid_report() {
        for kind in [AlertKind::Complete, AlertKind::Attention, AlertKind::Error] {
            for step in alert_pattern(kind, base_state()) {
                let report = step.state.report();
                assert_eq!(report.len(), crate::protocol::REPORT_LEN);
                assert_eq!(report[0], crate::protocol::REPORT_ID);
            }
        }
    }
}
