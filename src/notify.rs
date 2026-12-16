use std::time::Duration;

use crate::protocol::{Effect, KeyboardState, Rgb};

pub const COMPLETE_COLOR: Rgb = Rgb::new(0x00, 0xFF, 0x00);
pub const ATTENTION_COLOR: Rgb = Rgb::new(0xFF, 0xFF, 0x00);
pub const ERROR_COLOR: Rgb = Rgb::new(0xFF, 0x00, 0x00);

const FLASH_ON: Duration = Duration::from_millis(80);
const FLASH_GAP: Duration = Duration::from_millis(60);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlertKind {
    Complete,
    Attention,
    Error,
}

impl AlertKind {
    pub const ALL: [Self; 3] = [Self::Complete, Self::Attention, Self::Error];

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
pub enum Harness {
    OpenCode,
    Antigravity,
    ClaudeCode,
    Codex,
    Cursor,
}

impl Harness {
    pub const ALL: [Self; 5] = [
        Self::OpenCode,
        Self::Antigravity,
        Self::ClaudeCode,
        Self::Codex,
        Self::Cursor,
    ];

    pub fn from_name(input: &str) -> Option<Self> {
        match input.trim().to_ascii_lowercase().as_str() {
            "opencode" => Some(Self::OpenCode),
            "antigravity" => Some(Self::Antigravity),
            "claude-code" | "claude_code" | "claudecode" | "claude" => Some(Self::ClaudeCode),
            "codex" => Some(Self::Codex),
            "cursor" => Some(Self::Cursor),
            _ => None,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::OpenCode => "OpenCode",
            Self::Antigravity => "Antigravity",
            Self::ClaudeCode => "Claude Code",
            Self::Codex => "Codex",
            Self::Cursor => "Cursor",
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::OpenCode => "opencode",
            Self::Antigravity => "antigravity",
            Self::ClaudeCode => "claude-code",
            Self::Codex => "codex",
            Self::Cursor => "cursor",
        }
    }
}

impl std::fmt::Display for Harness {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.label())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NotifySettings {
    pub enabled: bool,
    pub opencode: bool,
    pub antigravity: bool,
    pub claude_code: bool,
    pub codex: bool,
    pub cursor: bool,
    pub complete_color: Rgb,
    pub attention_color: Rgb,
    pub error_color: Rgb,
}

impl Default for NotifySettings {
    fn default() -> Self {
        Self {
            enabled: true,
            opencode: false,
            antigravity: false,
            claude_code: false,
            codex: false,
            cursor: false,
            complete_color: COMPLETE_COLOR,
            attention_color: ATTENTION_COLOR,
            error_color: ERROR_COLOR,
        }
    }
}

impl NotifySettings {
    pub fn harness_enabled(self, harness: Harness) -> bool {
        match harness {
            Harness::OpenCode => self.opencode,
            Harness::Antigravity => self.antigravity,
            Harness::ClaudeCode => self.claude_code,
            Harness::Codex => self.codex,
            Harness::Cursor => self.cursor,
        }
    }

    pub fn set_harness(&mut self, harness: Harness, enabled: bool) {
        match harness {
            Harness::OpenCode => self.opencode = enabled,
            Harness::Antigravity => self.antigravity = enabled,
            Harness::ClaudeCode => self.claude_code = enabled,
            Harness::Codex => self.codex = enabled,
            Harness::Cursor => self.cursor = enabled,
        }
    }

    pub fn allows(self, source: Option<Harness>) -> bool {
        self.enabled && source.is_none_or(|harness| self.harness_enabled(harness))
    }

    pub fn color_for(self, kind: AlertKind) -> Rgb {
        match kind {
            AlertKind::Complete => self.complete_color,
            AlertKind::Attention => self.attention_color,
            AlertKind::Error => self.error_color,
        }
    }

    pub fn set_color(&mut self, kind: AlertKind, color: Rgb) {
        match kind {
            AlertKind::Complete => self.complete_color = color,
            AlertKind::Attention => self.attention_color = color,
            AlertKind::Error => self.error_color = color,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AlertStep {
    pub state: KeyboardState,
    pub hold: Duration,
}

pub fn alert_pattern(
    kind: AlertKind,
    base: KeyboardState,
    settings: NotifySettings,
) -> Option<Vec<AlertStep>> {
    if base.effect != Effect::Static {
        return None;
    }

    let flash = KeyboardState {
        color: settings.color_for(kind),
        ..base
    };

    Some(vec![
        AlertStep {
            state: flash,
            hold: FLASH_ON,
        },
        AlertStep {
            state: base,
            hold: FLASH_GAP,
        },
        AlertStep {
            state: flash,
            hold: FLASH_ON,
        },
        AlertStep {
            state: base,
            hold: Duration::ZERO,
        },
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base_state() -> KeyboardState {
        KeyboardState {
            effect: Effect::Static,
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
    fn parses_harness_names() {
        assert_eq!(Harness::from_name("opencode"), Some(Harness::OpenCode));
        assert_eq!(
            Harness::from_name("Antigravity"),
            Some(Harness::Antigravity)
        );
        assert_eq!(Harness::from_name("claude-code"), Some(Harness::ClaudeCode));
        assert_eq!(Harness::from_name("claude_code"), Some(Harness::ClaudeCode));
        assert_eq!(Harness::from_name("codex"), Some(Harness::Codex));
        assert_eq!(Harness::from_name("cursor"), Some(Harness::Cursor));
        assert_eq!(Harness::from_name("bogus"), None);
        for harness in Harness::ALL {
            assert_eq!(Harness::from_name(harness.name()), Some(harness));
        }
    }

    #[test]
    fn default_settings_enable_master_only_and_default_colors() {
        let settings = NotifySettings::default();

        assert!(settings.enabled);
        assert!(
            Harness::ALL
                .iter()
                .all(|harness| !settings.harness_enabled(*harness))
        );
        assert_eq!(settings.color_for(AlertKind::Complete), COMPLETE_COLOR);
        assert_eq!(settings.color_for(AlertKind::Attention), ATTENTION_COLOR);
        assert_eq!(settings.color_for(AlertKind::Error), ERROR_COLOR);
        assert_eq!(COMPLETE_COLOR, Rgb::new(0x00, 0xFF, 0x00));
        assert_eq!(ATTENTION_COLOR, Rgb::new(0xFF, 0xFF, 0x00));
        assert_eq!(ERROR_COLOR, Rgb::new(0xFF, 0x00, 0x00));
    }

    #[test]
    fn settings_allow_only_enabled_master_and_harness() {
        let mut settings = NotifySettings::default();

        assert!(settings.allows(None));
        assert!(!settings.allows(Some(Harness::OpenCode)));

        settings.set_harness(Harness::OpenCode, true);
        assert!(settings.allows(Some(Harness::OpenCode)));
        assert!(!settings.allows(Some(Harness::Cursor)));

        settings.enabled = false;
        assert!(!settings.allows(None));
        assert!(!settings.allows(Some(Harness::OpenCode)));
    }

    #[test]
    fn pattern_alternates_base_and_alert_color_without_going_dark() {
        let base = base_state();
        let mut settings = NotifySettings::default();
        settings.set_color(AlertKind::Complete, Rgb::new(0x01, 0x02, 0x03));

        for kind in AlertKind::ALL {
            let pattern = alert_pattern(kind, base, settings).unwrap();
            let color = settings.color_for(kind);
            let flash = KeyboardState { color, ..base };

            assert_eq!(pattern.len(), 4);
            assert_eq!(pattern[0].state, flash);
            assert_eq!(pattern[1].state, base);
            assert_eq!(pattern[2].state, flash);
            assert_eq!(pattern[3].state, base);
            assert_eq!(pattern[3].hold, Duration::ZERO);
            assert_eq!(pattern[0].hold, FLASH_ON);
            assert_eq!(pattern[1].hold, FLASH_GAP);
            assert_eq!(pattern[2].hold, FLASH_ON);
            assert!(pattern[0].hold <= Duration::from_millis(100));
            assert!(pattern[1].hold <= Duration::from_millis(100));
            assert!(
                pattern
                    .iter()
                    .all(|step| step.state.effect == Effect::Static),
                "alerts must never switch away from Static"
            );
            assert!(
                pattern
                    .iter()
                    .all(|step| step.state.brightness == base.brightness),
                "alerts must only change the color"
            );
            assert!(pattern.iter().all(|step| step.state.speed == base.speed));
        }
    }

    #[test]
    fn pattern_is_disabled_unless_effect_is_static() {
        let settings = NotifySettings::default();
        for effect in Effect::ALL
            .into_iter()
            .filter(|effect| *effect != Effect::Static)
        {
            let base = KeyboardState {
                effect,
                ..base_state()
            };
            assert_eq!(alert_pattern(AlertKind::Complete, base, settings), None);
        }
        assert!(alert_pattern(AlertKind::Complete, base_state(), settings).is_some());
    }

    #[test]
    fn every_pattern_step_builds_a_valid_report() {
        let settings = NotifySettings::default();
        for kind in AlertKind::ALL {
            for step in alert_pattern(kind, base_state(), settings).unwrap() {
                let report = step.state.report();
                assert_eq!(report.len(), crate::protocol::REPORT_LEN);
                assert_eq!(report[0], crate::protocol::REPORT_ID);
            }
        }
    }

    #[test]
    fn pattern_reports_change_only_variable_bytes_and_restore_the_base_report() {
        use crate::protocol::{
            BASE_REPORT, BRIGHT_OFFSET, COLOR_OFFSET_B, COLOR_OFFSET_G, COLOR_OFFSET_R,
            MODE_OFFSET, SPEED_OFFSET,
        };

        let bases = [
            base_state(),
            KeyboardState::default(),
            KeyboardState {
                effect: Effect::Static,
                brightness: 3,
                speed: 5,
                color: Rgb::new(0x00, 0x00, 0xFF),
            },
        ];
        let settings = NotifySettings::default();
        let variable = [
            MODE_OFFSET,
            BRIGHT_OFFSET,
            SPEED_OFFSET,
            COLOR_OFFSET_R,
            COLOR_OFFSET_G,
            COLOR_OFFSET_B,
        ];

        for base in bases {
            let base_report = base.report();
            for kind in AlertKind::ALL {
                let pattern = alert_pattern(kind, base, settings).unwrap();
                for step in &pattern {
                    let report = step.state.report();
                    for (offset, byte) in report.iter().enumerate() {
                        if !variable.contains(&offset) {
                            assert_eq!(
                                *byte, BASE_REPORT[offset],
                                "offset {offset} must stay constant across alert steps"
                            );
                        }
                    }
                    assert_eq!(
                        report[SPEED_OFFSET], base_report[SPEED_OFFSET],
                        "alert steps must preserve the saved speed byte"
                    );
                }
                assert_eq!(
                    pattern.last().unwrap().state.report(),
                    base_report,
                    "the final alert step must restore the base report byte for byte"
                );
            }
        }
    }
}
