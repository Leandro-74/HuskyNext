use std::sync::LazyLock;
use std::time::{Duration, Instant};

use iced::widget::{
    Container, Space, button, canvas, column, container, image, row, scrollable, text, text_input,
};
use iced::widget::{
    button::{Status as ButtonStatus, Style as ButtonStyle},
    container::Style as ContainerStyle,
    image::Handle as ImageHandle,
    text_input::{Status as InputStatus, Style as InputStyle},
    toggler::{Status as TogglerStatus, Style as TogglerStyle},
};
use iced::{
    Alignment, Background, Border, Color, Element, Font, Length, Padding, Point, Rectangle, Size,
    Subscription, Theme, mouse, window,
};

use crate::color::Hsv;
use crate::config::{self, Config, DeviceConfig};
use crate::device::{self, DeviceCandidate, DeviceError};
use crate::integrations::Installer;
use crate::notify::{
    ATTENTION_COLOR, AlertKind, COMPLETE_COLOR, ERROR_COLOR, Harness, NotifySettings,
};
use crate::protocol::{
    CONNECTION_TEST_COLOR, DEFAULT_SPEED, Effect, KeyboardState, MAX_BRIGHTNESS, MAX_SPEED,
    MIN_SPEED, Rgb, brightness_percent,
};

const VERSION: &str = env!("CARGO_PKG_VERSION");

// Neutral greys only: the keyboard color is the one strong hue in the interface.
const C_BG: Color = Color::from_rgb8(0x12, 0x12, 0x12);
const C_SURFACE: Color = Color::from_rgb8(0x1A, 0x1A, 0x1A);
const C_RAISED: Color = Color::from_rgb8(0x23, 0x23, 0x23);
const C_ACTIVE: Color = Color::from_rgb8(0x2C, 0x2C, 0x2C);
const C_BORDER: Color = Color::from_rgb8(0x26, 0x26, 0x26);
const C_CONTROL: Color = Color::from_rgb8(0x3A, 0x3A, 0x3A);
const C_TEXT: Color = Color::from_rgb8(0xF2, 0xF2, 0xF2);
const C_MUTED: Color = Color::from_rgb8(0xA8, 0xA8, 0xA8);
const C_FAINT: Color = Color::from_rgb8(0x8C, 0x8C, 0x8C);
const C_INK: Color = Color::from_rgb8(0x12, 0x12, 0x12);
const C_POSITIVE: Color = Color::from_rgb8(0x3F, 0xC0, 0x7A);
const C_WARNING: Color = Color::from_rgb8(0xE0, 0xB0, 0x4A);
const C_NEGATIVE: Color = Color::from_rgb8(0xE5, 0x56, 0x6F);
const C_CASE: Color = Color::from_rgb8(0x0B, 0x0B, 0x0B);
const C_KEYCAP: Color = Color::from_rgb8(0x24, 0x24, 0x24);
const C_LEGEND_UNLIT: Color = Color::from_rgb8(0x3A, 0x3A, 0x3A);

const SIDEBAR_WIDTH: f32 = 200.0;
const CONTENT_MAX_WIDTH: f32 = 1000.0;
const KEYBOARD_HEIGHT: f32 = 170.0;
const KEYBOARD_WIDTH: f32 = KEYBOARD_HEIGHT * (KEYBOARD_UNITS_WIDE + 2.0 * CASE_MARGIN_UNITS)
    / (KEYBOARD_UNITS_HIGH + 2.0 * CASE_MARGIN_UNITS);
const EFFECT_COLUMNS: usize = 4;
/// Fits "Use this device" on one line with wider fonts such as DejaVu Sans.
const USE_DEVICE_WIDTH: f32 = 124.0;
const PICKER_SIZE: f32 = 240.0;
const HUE_HEIGHT: f32 = 12.0;
const HUE_GAP: f32 = 12.0;
const PICKER_HEIGHT: f32 = PICKER_SIZE + HUE_GAP + HUE_HEIGHT;

const COLOR_PRESETS: [Rgb; 8] = [
    Rgb::WHITE,
    Rgb::new(0xFF, 0x2D, 0x55),
    Rgb::new(0xFF, 0x57, 0x33),
    Rgb::new(0xFF, 0xB0, 0x00),
    Rgb::new(0x00, 0xFF, 0x88),
    Rgb::new(0x00, 0xD1, 0xFF),
    Rgb::new(0x3B, 0x82, 0xF6),
    Rgb::new(0xA8, 0x55, 0xF7),
];

const ALERT_PRESETS: [Rgb; 7] = [
    Rgb::WHITE,
    COMPLETE_COLOR,
    ATTENTION_COLOR,
    ERROR_COLOR,
    Rgb::new(0xFF, 0x57, 0x33),
    Rgb::new(0x3B, 0x82, 0xF6),
    Rgb::new(0xA8, 0x55, 0xF7),
];
const APPLY_INTERVAL: Duration = Duration::from_millis(120);
const PREVIEW_FRAME: Duration = Duration::from_millis(33);
const SAVE_DELAY: Duration = Duration::from_millis(450);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Page {
    Lighting,
    Connection,
    Notifications,
    About,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NoticeKind {
    Info,
    Success,
    Warning,
    Error,
}

impl NoticeKind {
    fn color(self) -> Color {
        match self {
            Self::Info => C_MUTED,
            Self::Success => C_POSITIVE,
            Self::Warning => C_WARNING,
            Self::Error => C_NEGATIVE,
        }
    }
}

#[derive(Debug, Clone)]
struct Notice {
    kind: NoticeKind,
    title: String,
    detail: Option<String>,
}

impl Notice {
    fn new(kind: NoticeKind, title: impl Into<String>) -> Self {
        Self {
            kind,
            title: title.into(),
            detail: None,
        }
    }

    fn with_detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    fn info(title: impl Into<String>) -> Self {
        Self::new(NoticeKind::Info, title)
    }

    fn success(title: impl Into<String>) -> Self {
        Self::new(NoticeKind::Success, title)
    }

    fn warning(title: impl Into<String>) -> Self {
        Self::new(NoticeKind::Warning, title)
    }

    fn error(title: impl Into<String>) -> Self {
        Self::new(NoticeKind::Error, title)
    }
}

#[derive(Debug, Clone)]
enum Message {
    Navigate(Page),
    EffectSelected(Effect),
    BrightnessChanged(u8),
    SpeedChanged(u8),
    HexChanged(String),
    HexSubmitted,
    PresetColor(Rgb),
    PickerColor(Hsv),
    PickerReleased,
    Apply,
    AutoApplyTick,
    PreviewTick(Instant),
    ResetDefaults,
    DismissNotice,
    Rescan,
    ShowAllToggled(bool),
    TestDevice(String),
    UseDevice(String),
    ForgetDevice,
    ManualToggled,
    ManualVidChanged(String),
    ManualPidChanged(String),
    ManualIfaceChanged(String),
    ManualUsageChanged(String),
    ManualConnect,
    NotifyEnabledChanged(bool),
    HarnessToggled(Harness, bool),
    NotifyHexChanged(AlertKind, String),
    NotifyHexSubmitted(AlertKind),
    NotifyPresetColor(AlertKind, Rgb),
}

pub struct App {
    page: Page,
    config: Config,
    state: KeyboardState,
    picker_hsv: Hsv,
    picker_active: bool,
    picker_changed: bool,
    hex_input: String,
    hex_error: Option<String>,
    candidates: Vec<DeviceCandidate>,
    show_all_devices: bool,
    dirty: bool,
    auto_apply_paused: bool,
    pending_save: bool,
    save_ready_at: Option<Instant>,
    notice: Option<Notice>,
    manual_open: bool,
    manual_vid: String,
    manual_pid: String,
    manual_iface: String,
    manual_usage: String,
    notify_settings: NotifySettings,
    /// Effect from the last successful configuration write; alert playback reads the file.
    last_saved_effect: Effect,
    notify_hex_inputs: [String; 3],
    notify_hex_errors: [Option<String>; 3],
    installer: Option<Installer>,
    harness_detected: [bool; 5],
    preview_epoch: Instant,
    preview_time: f32,
    logo: ImageHandle,
}

impl App {
    pub fn new() -> Self {
        let loaded = config::load();
        let config = loaded.config;
        let state = config.keyboard_state();
        let notify_settings = config.notify_settings();

        let mut notice = loaded.warning.map(Notice::warning);
        let candidates = match device::discover() {
            Ok(candidates) => candidates,
            Err(error) => {
                notice = Some(
                    Notice::error("Failed to detect HID devices").with_detail(error.to_string()),
                );
                Vec::new()
            }
        };

        let saved_device = config.device();
        let selected_candidate =
            saved_device.and_then(|saved| device::find_candidate(&candidates, saved));

        if let Some(saved) = saved_device
            && selected_candidate.is_none()
            && notice.is_none()
        {
            notice = Some(
                Notice::warning("Configured keyboard not found").with_detail(format!(
                    "Searched for {:04X}:{:04X}. Check that the keyboard is connected or use the Connection page.",
                    saved.vendor_id, saved.product_id
                )),
            );
        }

        let manual_vid = saved_device
            .map(|saved| format!("{:04X}", saved.vendor_id))
            .unwrap_or_default();
        let manual_pid = saved_device
            .map(|saved| format!("{:04X}", saved.product_id))
            .unwrap_or_default();
        let manual_iface = saved_device
            .and_then(|saved| saved.interface_number)
            .map(|iface| iface.to_string())
            .unwrap_or_default();
        let manual_usage = saved_device
            .and_then(|saved| saved.usage_page)
            .map(|page| format!("{page:04X}"))
            .unwrap_or_default();

        let page = if saved_device.is_some() {
            Page::Lighting
        } else {
            Page::Connection
        };

        let show_all_devices = !candidates.iter().any(|candidate| candidate.vendor_specific);
        let installer = match Installer::system() {
            Ok(installer) => Some(installer),
            Err(error) => {
                let error = error.to_string();
                match &mut notice {
                    None => {
                        notice = Some(
                            Notice::warning("Harness integrations unavailable").with_detail(error),
                        );
                    }
                    Some(existing) => {
                        let addition = format!("Harness integrations unavailable: {error}");
                        existing.detail = Some(match existing.detail.take() {
                            Some(detail) => format!("{detail}; {addition}"),
                            None => addition,
                        });
                    }
                }
                None
            }
        };
        let harness_detected =
            Harness::ALL.map(|harness| installer.as_ref().is_some_and(|i| i.detect(harness)));

        if let Some(installer) = &installer {
            for harness in Harness::ALL {
                if notify_settings.harness_enabled(harness)
                    && installer.detect(harness)
                    && !installer.is_integrated(harness)
                    && let Err(error) = installer.install(harness)
                {
                    // Remaining harnesses are still installed; every failure stays visible.
                    let label = harness.label();
                    let error = error.to_string();
                    match &mut notice {
                        None => {
                            notice = Some(
                                Notice::warning(format!("Could not install {label} notifications"))
                                    .with_detail(error),
                            );
                        }
                        Some(existing) => {
                            let addition =
                                format!("Could not install {label} notifications: {error}");
                            existing.detail = Some(match existing.detail.take() {
                                Some(detail) => format!("{detail}; {addition}"),
                                None => addition,
                            });
                        }
                    }
                }
            }
        }

        Self {
            page,
            config,
            state,
            picker_hsv: Hsv::from_rgb(state.color),
            picker_active: false,
            picker_changed: false,
            hex_input: state.color.to_hex(),
            hex_error: None,
            candidates,
            show_all_devices,
            dirty: false,
            auto_apply_paused: false,
            pending_save: false,
            save_ready_at: None,
            notice,
            manual_open: false,
            manual_vid,
            manual_pid,
            manual_iface,
            manual_usage,
            notify_hex_inputs: [
                notify_settings.complete_color.to_hex(),
                notify_settings.attention_color.to_hex(),
                notify_settings.error_color.to_hex(),
            ],
            notify_hex_errors: [None, None, None],
            notify_settings,
            last_saved_effect: state.effect,
            installer,
            harness_detected,
            preview_epoch: Instant::now(),
            preview_time: 0.0,
            logo: ImageHandle::from_bytes(&include_bytes!("../assets/logo.png")[..]),
        }
    }

    fn current_candidate(&self) -> Option<&DeviceCandidate> {
        self.config
            .device()
            .and_then(|saved| device::find_candidate(&self.candidates, saved))
    }

    fn remember_candidate(&mut self, candidate: DeviceCandidate) {
        if let Some(existing) = self
            .candidates
            .iter_mut()
            .find(|existing| existing.path == candidate.path)
        {
            *existing = candidate;
        } else {
            self.candidates.push(candidate);
        }
    }

    fn mark_dirty(&mut self) {
        self.dirty = true;
        self.auto_apply_paused = false;

        if self.config.device().is_some() {
            self.pending_save = true;
            self.save_ready_at = Some(Instant::now() + SAVE_DELAY);
        } else {
            self.pending_save = false;
            self.save_ready_at = None;
        }
    }

    fn set_color(&mut self, color: Rgb) {
        self.state.color = color;
        self.hex_input = color.to_hex();
        self.hex_error = None;
        self.picker_hsv = Hsv::from_rgb_with_hue(color, self.picker_hsv.h);
        self.mark_dirty();
    }

    fn set_picker_color(&mut self, hsv: Hsv) {
        self.picker_hsv = hsv;
        self.state.color = hsv.to_rgb();
        self.hex_input = self.state.color.to_hex();
        self.hex_error = None;
    }

    fn sync_hex_input(&mut self) -> bool {
        match Rgb::from_hex(&self.hex_input) {
            Ok(color) => {
                self.state.color = color;
                self.picker_hsv = Hsv::from_rgb_with_hue(color, self.picker_hsv.h);
                self.hex_input = color.to_hex();
                self.hex_error = None;
                true
            }
            Err(error) => {
                self.hex_error = Some(error.to_string());
                false
            }
        }
    }

    fn set_notify_color(&mut self, kind: AlertKind, color: Rgb) {
        self.notify_settings.set_color(kind, color);
        let index = alert_kind_index(kind);
        self.notify_hex_inputs[index] = color.to_hex();
        self.notify_hex_errors[index] = None;
        if let Err(error) = self.save_notify_settings_result() {
            // Settings were restored by the transaction; only reset the edited field.
            self.notify_hex_inputs[index] = self.notify_settings.color_for(kind).to_hex();
            self.notify_settings_save_failed(error);
        }
    }

    fn save_notify_settings_result(&mut self) -> Result<(), String> {
        let previous = self.config.notify_settings();
        self.config.set_notify_settings(self.notify_settings);
        match self.config.save() {
            Ok(()) => {
                self.record_saved_effect();
                Ok(())
            }
            Err(error) => {
                self.config.set_notify_settings(previous);
                self.notify_settings = previous;
                Err(error.to_string())
            }
        }
    }

    /// Called only after a successful `config.save()`.
    ///
    /// When the saved effect leaves Static while alerts are on, alerts are turned off
    /// and the change is persisted through the pending save, never a nested save.
    fn record_saved_effect(&mut self) {
        let previous = self.last_saved_effect;
        self.last_saved_effect = self.config.keyboard_state().effect;

        if previous == Effect::Static
            && self.last_saved_effect != Effect::Static
            && self.notify_settings.enabled
        {
            self.notify_settings.enabled = false;
            self.config.set_notify_settings(self.notify_settings);
            self.pending_save = true;
            if self.save_ready_at.is_none() {
                self.save_ready_at = Some(Instant::now() + SAVE_DELAY);
            }
        }
    }

    /// Rejects turning alerts or a harness on unless the saved effect is Static.
    /// Turning them off is never rejected. Returns `true` when the request was rejected.
    fn reject_alert_activation(&mut self, enabled: bool) -> bool {
        if !enabled || self.last_saved_effect == Effect::Static {
            return false;
        }
        self.notice = Some(Notice::warning("Alerts not turned on").with_detail(format!(
            "Alerts can only be turned on while the effect is Static. The current effect is {}.",
            self.last_saved_effect.label()
        )));
        true
    }

    fn save_notify_settings(&mut self) {
        if let Err(error) = self.save_notify_settings_result() {
            self.notify_settings_save_failed(error);
        }
    }

    fn notify_settings_save_failed(&mut self, error: String) {
        self.notice = Some(
            Notice::warning("Notification settings not saved")
                .with_detail(format!("The configuration could not be written: {error}")),
        );
    }

    fn refresh_harness_detection(&mut self) {
        self.harness_detected =
            Harness::ALL.map(|harness| self.installer.as_ref().is_some_and(|i| i.detect(harness)));
    }

    fn set_harness_enabled(&mut self, harness: Harness, enabled: bool) {
        if enabled {
            self.enable_harness(harness);
        } else {
            self.disable_harness(harness);
        }
    }

    fn enable_harness(&mut self, harness: Harness) {
        let Some(installer) = self.installer.clone() else {
            self.notice = Some(
                Notice::error(format!("Could not enable {} notifications", harness.label()))
                    .with_detail(
                        "Harness integrations are unavailable because the HuskyNext installation could not be located.",
                    ),
            );
            return;
        };

        match installer.install(harness) {
            Ok(path) => {
                self.notify_settings.set_harness(harness, true);
                match self.save_notify_settings_result() {
                    Ok(()) => {
                        self.refresh_harness_detection();
                        self.notice = Some(
                            Notice::success(format!("{} notifications enabled", harness.label()))
                                .with_detail(format!(
                                    "HuskyNext installed its integration in {}.",
                                    path.display()
                                )),
                        );
                    }
                    Err(error) => {
                        self.notify_settings.set_harness(harness, false);
                        self.config.set_notify_settings(self.notify_settings);
                        let mut detail = format!("The configuration could not be written: {error}");
                        if let Err(rollback_error) = installer.uninstall(harness) {
                            detail.push_str(&format!(
                                " The integration could not be rolled back: {rollback_error}"
                            ));
                        }
                        self.refresh_harness_detection();
                        self.notice = Some(
                            Notice::error(format!(
                                "Could not enable {} notifications",
                                harness.label()
                            ))
                            .with_detail(detail),
                        );
                    }
                }
            }
            Err(error) => {
                self.refresh_harness_detection();
                self.notice = Some(
                    Notice::error(format!(
                        "Could not enable {} notifications",
                        harness.label()
                    ))
                    .with_detail(error.to_string()),
                );
            }
        }
    }

    fn disable_harness(&mut self, harness: Harness) {
        let installer = self.installer.clone();
        let integration_result = match &installer {
            Some(installer) => installer
                .uninstall(harness)
                .map_err(|error| error.to_string()),
            None => Err("the HuskyNext installation could not be located".to_string()),
        };

        self.notify_settings.set_harness(harness, false);
        match self.save_notify_settings_result() {
            Ok(()) => {
                if installer.is_some() {
                    self.refresh_harness_detection();
                    match integration_result {
                        Ok(path) => {
                            self.notice = Some(
                                Notice::info(format!("{} notifications disabled", harness.label()))
                                    .with_detail(format!(
                                        "Removed the HuskyNext integration from {}.",
                                        path.display()
                                    )),
                            );
                        }
                        Err(error) => {
                            self.notice = Some(
                                Notice::warning(format!(
                                    "{} notifications disabled with warnings",
                                    harness.label()
                                ))
                                .with_detail(format!(
                                    "The harness was disabled, but its integration could not be removed: {error}"
                                )),
                            );
                        }
                    }
                } else {
                    self.notice = Some(
                        Notice::warning(format!(
                            "{} notifications disabled with warnings",
                            harness.label()
                        ))
                        .with_detail(
                            "The harness was disabled, but its integration could not be removed: the HuskyNext installation could not be located.",
                        ),
                    );
                }
            }
            Err(error) => {
                self.notify_settings.set_harness(harness, true);
                self.config.set_notify_settings(self.notify_settings);
                let mut detail = format!("The configuration could not be written: {error}");
                if let Some(installer) = &installer {
                    // A harness that is no longer detected cannot be reinstalled.
                    if installer.detect(harness)
                        && let Err(rollback_error) = installer.install(harness)
                    {
                        detail.push_str(&format!(
                            " The integration could not be rolled back: {rollback_error}"
                        ));
                    }
                    self.refresh_harness_detection();
                }
                self.notice = Some(
                    Notice::error(format!(
                        "Could not disable {} notifications",
                        harness.label()
                    ))
                    .with_detail(detail),
                );
            }
        }
    }

    fn send_current_state(
        &mut self,
        saved: DeviceConfig,
    ) -> Result<(usize, DeviceCandidate), DeviceError> {
        match device::send_state_with_candidates(&self.candidates, saved, self.state) {
            Ok(result) => Ok(result),
            Err(error) if error.is_stale() => {
                self.candidates = device::discover()?;
                device::send_state_with_candidates(&self.candidates, saved, self.state)
            }
            Err(error) => Err(error),
        }
    }

    fn apply(&mut self, manual: bool) {
        if manual && !self.sync_hex_input() {
            self.notice = Some(
                Notice::error("Invalid color").with_detail(
                    self.hex_error
                        .clone()
                        .unwrap_or_else(|| "Use the RRGGBB format.".to_string()),
                ),
            );
            return;
        }

        let Some(saved) = self.config.device() else {
            if manual {
                self.page = Page::Connection;
                self.notice = Some(
                    Notice::warning("No keyboard configured")
                        .with_detail("Choose the lighting device on the Connection page."),
                );
            }
            return;
        };

        match self.send_current_state(saved) {
            Ok((sent, candidate)) => {
                self.dirty = false;
                self.auto_apply_paused = false;
                self.config.set_device(candidate.device_config());
                self.config.set_state(self.state);
                self.remember_candidate(candidate.clone());

                if manual {
                    self.pending_save = false;
                    self.save_ready_at = None;
                    let save_error = self.config.save().err();
                    if save_error.is_none() {
                        self.record_saved_effect();
                    }
                    self.notice = Some(match save_error {
                        Some(error) => Notice::warning("Lighting sent, but not saved")
                            .with_detail(format!(
                                "The keyboard received {sent} bytes, but the configuration could not be written: {error}"
                            )),
                        None => Notice::success("Lighting applied").with_detail(format!(
                            "{sent} bytes sent to {}.",
                            candidate.display_name()
                        )),
                    });
                } else {
                    self.pending_save = true;
                    if self.save_ready_at.is_none() {
                        self.save_ready_at = Some(Instant::now() + SAVE_DELAY);
                    }
                    if self
                        .notice
                        .as_ref()
                        .is_some_and(|notice| notice.kind == NoticeKind::Error)
                    {
                        self.notice = None;
                    }
                }
            }
            Err(error) => {
                self.dirty = true;
                if manual {
                    self.notice = Some(device_error_notice("Could not apply the lighting", &error));
                    if matches!(
                        error,
                        DeviceError::NotFound | DeviceError::Permission { .. }
                    ) {
                        self.page = Page::Connection;
                    }
                } else {
                    self.auto_apply_paused = true;
                    self.pending_save = false;
                    self.save_ready_at = None;
                    self.notice =
                        Some(device_error_notice("Failed to apply automatically", &error));
                }
            }
        }
    }

    fn auto_apply_tick(&mut self) {
        if self.dirty
            && !self.auto_apply_paused
            && !self.picker_active
            && self.config.device().is_some()
        {
            self.apply(false);
        }

        self.flush_pending_save();
    }

    fn flush_pending_save(&mut self) {
        if !self.pending_save || self.dirty {
            return;
        }

        let Some(deadline) = self.save_ready_at else {
            return;
        };

        if Instant::now() < deadline {
            return;
        }

        self.pending_save = false;
        self.save_ready_at = None;

        match self.config.save() {
            Ok(()) => self.record_saved_effect(),
            Err(error) => {
                self.notice = Some(Notice::warning("Configuration not saved").with_detail(
                    format!("The lighting was applied, but the file could not be written: {error}"),
                ));
            }
        }
    }

    fn subscription(&self) -> Subscription<Message> {
        let needs_tick = (self.dirty
            && !self.auto_apply_paused
            && !self.picker_active
            && self.config.device().is_some())
            || self.pending_save;

        let auto_apply = if needs_tick {
            iced::time::every(APPLY_INTERVAL).map(|_| Message::AutoApplyTick)
        } else {
            Subscription::none()
        };

        // The preview only animates while it is visible and something can move.
        let preview = if self.page == Page::Lighting
            && effect_is_animated(self.state.effect)
            && self.state.brightness > 0
        {
            iced::time::every(PREVIEW_FRAME).map(Message::PreviewTick)
        } else {
            Subscription::none()
        };

        Subscription::batch([auto_apply, preview])
    }

    fn rescan(&mut self) {
        match device::discover() {
            Ok(candidates) => {
                self.candidates = candidates;
                if !self.show_all_devices
                    && !self
                        .candidates
                        .iter()
                        .any(|candidate| candidate.vendor_specific)
                {
                    self.show_all_devices = true;
                }

                let saved = self.config.device();
                let current =
                    saved.and_then(|saved| device::find_candidate(&self.candidates, saved));

                self.notice = Some(match (saved, current) {
                    (Some(_), Some(_)) => Notice::success("Devices updated")
                        .with_detail("The configured keyboard was found."),
                    (Some(_), None) => Notice::warning("Configured keyboard not found")
                        .with_detail("Other HID devices may be available in the list."),
                    (None, _) => Notice::info("Devices updated")
                        .with_detail(format!("{} HID device(s) found.", self.candidates.len())),
                });
            }
            Err(error) => {
                self.notice =
                    Some(Notice::error("Failed to detect devices").with_detail(error.to_string()));
            }
        }
    }

    fn test_candidate(&mut self, path: &str) {
        let Some(candidate) = self
            .candidates
            .iter()
            .find(|candidate| candidate.path == path)
            .cloned()
        else {
            self.notice = Some(Notice::error("Device is no longer in the list"));
            return;
        };

        let test_state = KeyboardState {
            effect: Effect::Static,
            brightness: MAX_BRIGHTNESS,
            speed: DEFAULT_SPEED,
            color: CONNECTION_TEST_COLOR,
        };

        match device::write_to_candidate(&candidate, &test_state.report()) {
            Ok(sent) => {
                self.notice = Some(
                    Notice::success("Test sent")
                        .with_detail(format!(
                            "{sent} bytes sent to {}. Did the light turn purple ({})? If so, use “Use this device”.",
                            candidate.display_name(),
                            CONNECTION_TEST_COLOR.to_hex()
                        )),
                );
            }
            Err(error) => {
                self.notice = Some(device_error_notice("Test failed", &error));
            }
        }
    }

    fn use_candidate(&mut self, path: &str) {
        let Some(candidate) = self
            .candidates
            .iter()
            .find(|candidate| candidate.path == path)
            .cloned()
        else {
            self.notice = Some(Notice::error("Device is no longer in the list"));
            return;
        };

        match device::write_to_candidate(&candidate, &self.state.report()) {
            Ok(sent) => {
                self.config.set_device(candidate.device_config());
                self.config.set_state(self.state);
                self.dirty = false;
                self.auto_apply_paused = false;
                self.pending_save = false;
                self.save_ready_at = None;
                self.remember_candidate(candidate.clone());
                self.manual_vid = format!("{:04X}", candidate.vendor_id);
                self.manual_pid = format!("{:04X}", candidate.product_id);
                self.manual_iface = candidate.interface_number.to_string();
                self.manual_usage = format!("{:04X}", candidate.usage_page);
                self.page = Page::Lighting;

                let save_error = self.config.save().err();
                if save_error.is_none() {
                    self.record_saved_effect();
                }
                self.notice = Some(match save_error {
                    Some(error) => Notice::warning("Device connected, but not saved")
                        .with_detail(format!(
                            "The keyboard received {sent} bytes, but the configuration could not be written: {error}"
                        )),
                    None => Notice::success("Keyboard configured").with_detail(format!(
                        "{} — {sent} bytes sent.",
                        candidate.display_name()
                    )),
                });
            }
            Err(error) => {
                self.notice = Some(device_error_notice("Could not use this device", &error));
            }
        }
    }

    fn forget_device(&mut self) {
        self.config.clear_device();
        self.dirty = false;
        self.auto_apply_paused = false;
        self.pending_save = false;
        self.save_ready_at = None;

        match self.config.save() {
            Ok(()) => {
                self.record_saved_effect();
                self.page = Page::Connection;
                self.notice =
                    Some(Notice::info("Device forgotten").with_detail(
                        "Choose another device from the list or enter the IDs manually.",
                    ));
            }
            Err(error) => {
                self.notice = Some(
                    Notice::warning("Device removed from the session, but not from the file")
                        .with_detail(error.to_string()),
                );
            }
        }
    }

    fn manual_connect(&mut self) {
        let saved = match parse_manual_device(
            &self.manual_vid,
            &self.manual_pid,
            &self.manual_iface,
            &self.manual_usage,
        ) {
            Ok(saved) => saved,
            Err(error) => {
                let notice = Notice::error(error.title);
                self.notice = Some(match error.detail {
                    Some(detail) => notice.with_detail(detail),
                    None => notice,
                });
                return;
            }
        };

        match device::find_candidate(&self.candidates, saved) {
            Some(candidate) => {
                let path = candidate.path.clone();
                self.use_candidate(&path);
            }
            None => {
                self.notice = Some(
                    Notice::error("No matching device")
                        .with_detail(format!(
                            "Could not find {:04X}:{:04X} in the current enumeration. Click “Detect again” or check the VID/PID with lsusb.",
                            saved.vendor_id, saved.product_id
                        )),
                );
            }
        }
    }

    fn update(&mut self, message: Message) {
        match message {
            Message::Navigate(page) => {
                if page == Page::Notifications {
                    self.refresh_harness_detection();
                }
                self.page = page;
            }
            // Clicking the selected segment again must not resend or save.
            Message::EffectSelected(effect) => {
                if effect != self.state.effect {
                    self.state.effect = effect;
                    self.mark_dirty();
                }
            }
            Message::BrightnessChanged(brightness) => {
                let brightness = brightness.min(MAX_BRIGHTNESS);
                if brightness != self.state.brightness {
                    self.state.brightness = brightness;
                    self.mark_dirty();
                }
            }
            Message::SpeedChanged(speed) => {
                let speed = speed.clamp(MIN_SPEED, MAX_SPEED);
                if speed != self.state.speed {
                    self.state.speed = speed;
                    self.mark_dirty();
                }
            }
            Message::HexChanged(value) => {
                self.hex_input = value;
                if let Ok(color) = Rgb::from_hex(&self.hex_input) {
                    self.state.color = color;
                    self.picker_hsv = Hsv::from_rgb_with_hue(color, self.picker_hsv.h);
                    self.hex_error = None;
                    self.mark_dirty();
                }
            }
            Message::HexSubmitted => {
                if self.sync_hex_input() {
                    self.mark_dirty();
                }
            }
            Message::PresetColor(color) => self.set_color(color),
            Message::PickerColor(hsv) => {
                self.picker_active = true;
                if hsv.to_rgb() != self.state.color {
                    self.picker_changed = true;
                }
                self.set_picker_color(hsv);
            }
            Message::PickerReleased => {
                if self.picker_active {
                    self.picker_active = false;
                    if self.picker_changed || self.dirty {
                        self.mark_dirty();
                        self.apply(false);
                    }
                    self.picker_changed = false;
                }
            }
            Message::Apply => {
                self.picker_active = false;
                self.apply(true);
            }
            Message::AutoApplyTick => self.auto_apply_tick(),
            Message::PreviewTick(now) => {
                // Wrapped hourly so the f32 clock keeps sub-millisecond precision.
                let elapsed = now.saturating_duration_since(self.preview_epoch);
                self.preview_time = (elapsed.as_secs_f64() % 3600.0) as f32;
            }
            Message::ResetDefaults => {
                self.state = KeyboardState::default();
                self.picker_hsv = Hsv::from_rgb(self.state.color);
                self.hex_input = self.state.color.to_hex();
                self.hex_error = None;
                self.mark_dirty();
                self.notice = Some(Notice::info("Defaults restored").with_detail(
                    if self.config.device().is_some() {
                        "The lighting will be synchronized automatically."
                    } else {
                        "Configure the keyboard on the Connection page to send."
                    },
                ));
            }
            Message::NotifyEnabledChanged(enabled) => {
                if self.reject_alert_activation(enabled) {
                    return;
                }
                self.notify_settings.enabled = enabled;
                self.save_notify_settings();
            }
            Message::HarnessToggled(harness, enabled) => {
                if self.reject_alert_activation(enabled) {
                    return;
                }
                self.set_harness_enabled(harness, enabled);
            }
            Message::NotifyHexChanged(kind, value) => {
                let index = alert_kind_index(kind);
                self.notify_hex_inputs[index] = value;
                self.notify_hex_errors[index] = None;
            }
            Message::NotifyHexSubmitted(kind) => {
                let index = alert_kind_index(kind);
                let input = self.notify_hex_inputs[index].clone();
                match Rgb::from_hex(&input) {
                    Ok(color) => self.set_notify_color(kind, color),
                    Err(error) => self.notify_hex_errors[index] = Some(error.to_string()),
                }
            }
            Message::NotifyPresetColor(kind, color) => self.set_notify_color(kind, color),
            Message::DismissNotice => self.notice = None,
            Message::Rescan => self.rescan(),
            Message::ShowAllToggled(show_all) => self.show_all_devices = show_all,
            Message::TestDevice(path) => self.test_candidate(&path),
            Message::UseDevice(path) => self.use_candidate(&path),
            Message::ForgetDevice => self.forget_device(),
            Message::ManualToggled => self.manual_open = !self.manual_open,
            Message::ManualVidChanged(value) => self.manual_vid = value,
            Message::ManualPidChanged(value) => self.manual_pid = value,
            Message::ManualIfaceChanged(value) => self.manual_iface = value,
            Message::ManualUsageChanged(value) => self.manual_usage = value,
            Message::ManualConnect => self.manual_connect(),
        }
    }

    fn theme(&self) -> Theme {
        Theme::custom(
            "HuskyNext",
            iced::theme::Palette {
                background: C_BG,
                text: C_TEXT,
                primary: C_TEXT,
                success: C_POSITIVE,
                warning: C_WARNING,
                danger: C_NEGATIVE,
            },
        )
    }

    fn view(&self) -> Element<'_, Message> {
        let content = match self.page {
            Page::Lighting => self.lighting_page(),
            Page::Connection => self.connection_page(),
            Page::Notifications => self.notifications_page(),
            Page::About => self.about_page(),
        };

        row![
            self.sidebar(),
            vertical_rule(),
            scrollable(
                container(content)
                    .width(Length::Fill)
                    .max_width(CONTENT_MAX_WIDTH)
                    .padding([24, 32])
            )
            .width(Length::Fill)
            .height(Length::Fill),
        ]
        .height(Length::Fill)
        .into()
    }

    fn device_status(&self) -> (Color, &'static str) {
        if self.config.device().is_none() {
            (C_FAINT, "No keyboard set up")
        } else if self.current_candidate().is_some() {
            (C_POSITIVE, "Keyboard connected")
        } else {
            (C_WARNING, "Keyboard not found")
        }
    }

    fn sidebar(&self) -> Element<'_, Message> {
        let brand = row![
            image(self.logo.clone()).width(28).height(28),
            column![
                text("HuskyNext").size(15).font(bold()),
                text("Husky Sled").size(12).color(C_FAINT),
            ],
        ]
        .spacing(10)
        .align_y(Alignment::Center);

        let nav = column![
            nav_button("Lighting", Page::Lighting, self.page),
            nav_button("Connection", Page::Connection, self.page),
            nav_button("Notifications", Page::Notifications, self.page),
            nav_button("About", Page::About, self.page),
        ]
        .spacing(2);

        let (status_color, status_text) = self.device_status();
        let mut status = column![
            row![dot(status_color), text(status_text).size(12).color(C_TEXT)]
                .spacing(8)
                .align_y(Alignment::Center),
        ]
        .spacing(2);
        if let Some(candidate) = self.current_candidate() {
            status = status.push(
                container(text(candidate.display_name()).size(11).color(C_FAINT))
                    .padding(Padding::ZERO.left(16)),
            );
        }

        container(
            column![
                container(brand).padding([0, 12]),
                nav,
                Space::new().height(Length::Fill),
                container(
                    column![
                        status,
                        text(format!("Version {VERSION}")).size(11).color(C_FAINT),
                    ]
                    .spacing(14),
                )
                .padding([0, 12]),
            ]
            .spacing(28),
        )
        .padding([20, 10])
        .width(Length::Fixed(SIDEBAR_WIDTH))
        .height(Length::Fill)
        .into()
    }

    fn sync_status(&self) -> Element<'_, Message> {
        let has_device = self.config.device().is_some();
        let (color, label) = if !has_device {
            (C_WARNING, "No keyboard set up")
        } else if self.auto_apply_paused {
            (C_NEGATIVE, "Last change was not applied")
        } else if self.current_candidate().is_none() {
            (C_WARNING, "Keyboard not connected")
        } else if self.picker_active {
            (C_FAINT, "Release to apply")
        } else if self.dirty {
            (C_FAINT, "Applying…")
        } else if self.pending_save {
            (C_FAINT, "Saving…")
        } else {
            (C_POSITIVE, "Applied")
        };

        let mut status = row![dot(color), text(label).size(12).color(C_MUTED)]
            .spacing(8)
            .align_y(Alignment::Center);

        if !has_device {
            status = status.push(
                button(text("Set up").size(12))
                    .padding([5, 10])
                    .style(secondary_button)
                    .on_press(Message::Navigate(Page::Connection)),
            );
        } else if self.auto_apply_paused {
            status = status.push(
                button(text("Try again").size(12))
                    .padding([5, 10])
                    .style(secondary_button)
                    .on_press(Message::Apply),
            );
        }

        status
            .push(Space::new().width(Length::Fixed(4.0)))
            .push(
                button(text("Restore defaults").size(12))
                    .padding([5, 10])
                    .style(ghost_button)
                    .on_press(Message::ResetDefaults),
            )
            .into()
    }

    fn keyboard_stage(&self) -> Element<'_, Message> {
        let animated = effect_is_animated(self.state.effect);
        let detail = if self.state.effect == Effect::Off {
            "Lighting is off".to_string()
        } else if animated {
            // One fact per line, so wider fonts do not break a line in the middle.
            format!(
                "{}% brightness\n{} speed",
                brightness_percent(self.state.brightness),
                speed_label(self.state.speed)
            )
        } else {
            format!("{}% brightness", brightness_percent(self.state.brightness))
        };

        let summary = column![
            text(self.state.effect.label()).size(20).font(bold()),
            text(detail).size(13).color(C_MUTED),
            row![
                container(Space::new())
                    .width(Length::Fixed(14.0))
                    .height(Length::Fixed(14.0))
                    .style(swatch_style(iced_color(self.state.color))),
                text(self.state.color.to_hex())
                    .size(13)
                    .font(Font::MONOSPACE)
                    .color(C_MUTED),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        ]
        .spacing(6)
        .width(Length::Fill);

        container(
            row![
                canvas::Canvas::new(KeyboardPreview {
                    color: self.state.color,
                    brightness: self.state.brightness,
                    speed: self.state.speed,
                    effect: self.state.effect,
                    time: self.preview_time,
                })
                .width(Length::Fixed(KEYBOARD_WIDTH))
                .height(Length::Fixed(KEYBOARD_HEIGHT)),
                summary,
            ]
            .spacing(32)
            .align_y(Alignment::Center),
        )
        .padding([16, 20])
        .width(Length::Fill)
        .style(panel_style)
        .into()
    }

    fn lighting_page(&self) -> Element<'_, Message> {
        let mut content = column![title_row("Lighting", Some(self.sync_status()))].spacing(20);
        if let Some(notice) = self.notice_view() {
            content = content.push(notice);
        }

        let preview = self.keyboard_stage();

        let effects = column![section_label("Effect"), effect_grid(self.state.effect)].spacing(10);

        let brightness_options: Vec<(String, u8)> = (0..=MAX_BRIGHTNESS)
            .map(|level| (format!("{}%", brightness_percent(level)), level))
            .collect();
        let brightness = column![
            section_label("Brightness"),
            segmented(
                brightness_options,
                self.state.brightness,
                Message::BrightnessChanged
            ),
        ]
        .spacing(10);

        let animated = effect_is_animated(self.state.effect);
        let mut speed_header = row![section_label("Speed"), Space::new().width(Length::Fill)]
            .align_y(Alignment::Center);
        if !animated {
            speed_header = speed_header.push(
                text(format!("Not used by {}", self.state.effect.label()))
                    .size(12)
                    .color(C_FAINT),
            );
        }
        let speed_options: Vec<(String, u8)> = (MIN_SPEED..=MAX_SPEED)
            .map(|level| (speed_label(level).to_string(), level))
            .collect();
        let speed = column![
            speed_header,
            segmented(speed_options, self.state.speed, Message::SpeedChanged),
        ]
        .spacing(10);

        let left = column![effects, brightness, speed]
            .spacing(22)
            .width(Length::Fill);

        content
            .push(preview)
            .push(
                row![left, self.color_column()]
                    .spacing(32)
                    .align_y(Alignment::Start),
            )
            .into()
    }

    fn color_column(&self) -> Element<'_, Message> {
        let picker = canvas::Canvas::new(ColorPicker {
            hsv: self.picker_hsv,
        })
        .width(Length::Fixed(PICKER_SIZE))
        .height(Length::Fixed(PICKER_HEIGHT));

        let hex_row = row![
            container(Space::new())
                .width(Length::Fixed(36.0))
                .height(Length::Fixed(36.0))
                .style(swatch_style(iced_color(self.state.color))),
            text_input("#RRGGBB", &self.hex_input)
                .on_input(Message::HexChanged)
                .on_submit(Message::HexSubmitted)
                .padding([8, 10])
                .size(14)
                .font(Font::MONOSPACE)
                .style(input_style(self.hex_error.is_some())),
        ]
        .spacing(8)
        .align_y(Alignment::Center);

        let mut column = column![section_label("Color"), picker, hex_row]
            .spacing(10)
            .width(Length::Fixed(PICKER_SIZE));

        if let Some(error) = &self.hex_error {
            column = column.push(text(error.clone()).size(12).color(C_NEGATIVE));
        }

        let mut presets = row![].spacing(6);
        for rgb in COLOR_PRESETS {
            presets = presets.push(preset_button(
                rgb,
                rgb == self.state.color,
                Message::PresetColor(rgb),
            ));
        }

        column.push(presets).into()
    }

    fn connection_page(&self) -> Element<'_, Message> {
        let detect = button(text("Detect again").size(12))
            .padding([6, 12])
            .style(secondary_button)
            .on_press(Message::Rescan);

        let mut content = column![title_row("Connection", Some(detect.into()))].spacing(24);
        if let Some(notice) = self.notice_view() {
            content = content.push(notice);
        }

        content = content.push(self.current_device_panel());
        content = content.push(self.detected_devices_section());
        content = content.push(self.manual_section());
        if cfg!(target_os = "linux") {
            content = content.push(udev_section());
        }
        content.into()
    }

    fn current_device_panel(&self) -> Element<'_, Message> {
        let body: Element<'_, Message> = match self.config.device() {
            Some(saved) => match self.current_candidate() {
                Some(candidate) => row![
                    column![
                        row![dot(C_POSITIVE), text("Connected").size(12).color(C_MUTED)]
                            .spacing(8)
                            .align_y(Alignment::Center),
                        text(candidate.display_name()).size(16).font(bold()),
                        text(candidate.ids()).size(12).color(C_FAINT),
                    ]
                    .spacing(4)
                    .width(Length::Fill),
                    button(text("Test").size(12))
                        .padding([6, 12])
                        .style(secondary_button)
                        .on_press(Message::TestDevice(candidate.path.clone())),
                    button(text("Forget device").size(12))
                        .padding([6, 12])
                        .style(danger_button)
                        .on_press(Message::ForgetDevice),
                ]
                .spacing(8)
                .align_y(Alignment::Center)
                .into(),
                None => row![
                    column![
                        row![dot(C_WARNING), text("Not found").size(12).color(C_MUTED)]
                            .spacing(8)
                            .align_y(Alignment::Center),
                        text("Saved keyboard").size(16).font(bold()),
                        text(format!(
                            "{:04X}:{:04X} · interface {}",
                            saved.vendor_id,
                            saved.product_id,
                            saved
                                .interface_number
                                .map(|iface| iface.to_string())
                                .unwrap_or_else(|| "auto".to_string())
                        ))
                        .size(12)
                        .color(C_FAINT),
                        text("Connect the keyboard and choose Detect again, or pick another device below.")
                            .size(12)
                            .color(C_MUTED),
                    ]
                    .spacing(4)
                    .width(Length::Fill),
                    button(text("Forget device").size(12))
                        .padding([6, 12])
                        .style(danger_button)
                        .on_press(Message::ForgetDevice),
                ]
                .spacing(8)
                .align_y(Alignment::Center)
                .into(),
            },
            None => column![
                text("No keyboard set up").size(16).font(bold()),
                text("Find the lighting interface below: Test flashes it purple, Use this device saves it.")
                    .size(12)
                    .color(C_MUTED),
            ]
            .spacing(4)
            .into(),
        };

        panel(body).into()
    }

    fn detected_devices_section(&self) -> Element<'_, Message> {
        let visible: Vec<_> = self
            .candidates
            .iter()
            .filter(|candidate| self.show_all_devices || candidate.vendor_specific)
            .collect();

        let current_path = self
            .current_candidate()
            .map(|candidate| candidate.path.as_str());

        let header = row![
            section_label("Detected devices"),
            text(format!(
                "{} shown of {}",
                visible.len(),
                self.candidates.len()
            ))
            .size(12)
            .color(C_FAINT),
            Space::new().width(Length::Fill),
            iced::widget::toggler(self.show_all_devices)
                .label("Show all HID devices")
                .text_size(12)
                .on_toggle(Message::ShowAllToggled)
                .style(toggler_style),
        ]
        .spacing(10)
        .align_y(Alignment::Center);

        let list: Element<'_, Message> = if visible.is_empty() {
            panel(
                text("No devices found. Connect the keyboard and choose Detect again.")
                    .size(12)
                    .color(C_MUTED),
            )
            .into()
        } else {
            list_panel(
                visible
                    .into_iter()
                    .map(|candidate| {
                        let in_use = current_path == Some(candidate.path.as_str());
                        self.candidate_row(candidate, in_use)
                    })
                    .collect(),
            )
        };

        column![header, list].spacing(10).into()
    }

    fn candidate_row(&self, candidate: &DeviceCandidate, in_use: bool) -> Element<'_, Message> {
        let mut name = row![text(candidate.display_name()).size(14)]
            .spacing(8)
            .align_y(Alignment::Center);
        if candidate.vendor_specific {
            name = name.push(tag("Vendor-specific"));
        }

        let mut actions = row![
            button(text("Test").size(12))
                .padding([5, 10])
                .style(secondary_button)
                .on_press(Message::TestDevice(candidate.path.clone())),
        ]
        .spacing(8)
        .align_y(Alignment::Center);

        if in_use {
            actions = actions.push(
                container(text("In use").size(12).color(C_POSITIVE))
                    .width(Length::Fixed(USE_DEVICE_WIDTH))
                    .align_x(Alignment::Center),
            );
        } else {
            actions = actions.push(
                button(
                    text("Use this device")
                        .size(12)
                        .width(Length::Fill)
                        .align_x(Alignment::Center),
                )
                .width(Length::Fixed(USE_DEVICE_WIDTH))
                .padding([5, 10])
                .style(primary_button)
                .on_press(Message::UseDevice(candidate.path.clone())),
            );
        }

        row![
            column![name, text(candidate.ids()).size(12).color(C_FAINT)]
                .spacing(3)
                .width(Length::Fill),
            actions,
        ]
        .spacing(12)
        .align_y(Alignment::Center)
        .into()
    }

    fn manual_section(&self) -> Element<'_, Message> {
        let header = row![
            section_label("Manual setup"),
            Space::new().width(Length::Fill),
            button(text(if self.manual_open { "Hide" } else { "Show" }).size(12))
                .padding([5, 10])
                .style(ghost_button)
                .on_press(Message::ManualToggled),
        ]
        .align_y(Alignment::Center);

        if !self.manual_open {
            return column![
                header,
                text("Enter the vendor and product IDs yourself when the keyboard is not listed.")
                    .size(12)
                    .color(C_FAINT),
            ]
            .spacing(6)
            .into();
        }

        column![
            header,
            panel(
                column![
                    text("Leave Interface and Usage page empty to match any.")
                        .size(12)
                        .color(C_MUTED),
                    row![
                        field(
                            "Vendor ID",
                            "0C45",
                            &self.manual_vid,
                            Message::ManualVidChanged
                        ),
                        field(
                            "Product ID",
                            "8501",
                            &self.manual_pid,
                            Message::ManualPidChanged
                        ),
                        field(
                            "Interface",
                            "any",
                            &self.manual_iface,
                            Message::ManualIfaceChanged
                        ),
                        field(
                            "Usage page",
                            "any",
                            &self.manual_usage,
                            Message::ManualUsageChanged
                        ),
                        button(text("Connect").size(13))
                            .padding([8, 16])
                            .style(primary_button)
                            .on_press(Message::ManualConnect),
                    ]
                    .spacing(10)
                    .align_y(Alignment::End),
                ]
                .spacing(12),
            ),
        ]
        .spacing(10)
        .into()
    }

    fn notifications_page(&self) -> Element<'_, Message> {
        let mut content = column![title_row("Notifications", None)].spacing(24);
        if let Some(notice) = self.notice_view() {
            content = content.push(notice);
        }

        let notifications_enabled = self.notify_settings.enabled;
        let saved_effect = self.last_saved_effect;

        let mut master = column![
            row![
                column![
                    text("Keyboard alerts").size(15).font(bold()),
                    text("Flash the keyboard when a coding agent finishes, needs your attention, or fails.")
                        .size(12)
                        .color(C_MUTED),
                ]
                .spacing(4)
                .width(Length::Fill),
                iced::widget::toggler(notifications_enabled)
                    .on_toggle(Message::NotifyEnabledChanged)
                    .style(toggler_style),
            ]
            .spacing(16)
            .align_y(Alignment::Center),
        ]
        .spacing(12);

        if saved_effect == Effect::Static {
            master = master.push(
                text("Alerts flash only while the effect is Static.")
                    .size(12)
                    .color(C_FAINT),
            );
        } else {
            master = master.push(
                row![
                    dot(C_WARNING),
                    text(format!(
                        "Alerts flash only while the effect is Static. The current effect is {}, so alerts are skipped.",
                        saved_effect.label()
                    ))
                    .size(12)
                    .color(C_MUTED),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            );
        }

        let mut harness_rows = Vec::new();
        for harness in Harness::ALL {
            let enabled = self.notify_settings.harness_enabled(harness);
            let detected = self.harness_detected[harness_index(harness)];
            let can_toggle = notifications_enabled && (detected || enabled);

            harness_rows.push(
                row![
                    text(harness.label()).size(14).width(Length::Fill).color(
                        if notifications_enabled {
                            C_TEXT
                        } else {
                            C_FAINT
                        }
                    ),
                    text(if detected { "Detected" } else { "Not found" })
                        .size(12)
                        .color(if detected { C_FAINT } else { C_WARNING }),
                    iced::widget::toggler(enabled)
                        .on_toggle_maybe(if can_toggle {
                            Some(move |enabled| Message::HarnessToggled(harness, enabled))
                        } else {
                            None
                        })
                        .style(toggler_style),
                ]
                .spacing(16)
                .align_y(Alignment::Center)
                .into(),
            );
        }

        let harness_note = if !notifications_enabled {
            "Turn on keyboard alerts to choose harnesses."
        } else if !Harness::ALL
            .iter()
            .any(|harness| self.notify_settings.harness_enabled(*harness))
        {
            "No harness is on yet. Turning one on installs its hook; turning it off removes it."
        } else {
            "Turning a harness on installs its hook; turning it off removes it."
        };

        let harnesses = column![
            section_label("Harnesses"),
            list_panel(harness_rows),
            text(harness_note).size(12).color(C_FAINT),
        ]
        .spacing(10);

        let mut color_rows = Vec::new();
        for kind in AlertKind::ALL {
            let index = alert_kind_index(kind);
            let current = self.notify_settings.color_for(kind);
            let error = self.notify_hex_errors[index].clone();

            let mut presets = row![].spacing(6);
            for rgb in ALERT_PRESETS {
                presets = presets.push(preset_button(
                    rgb,
                    rgb == current,
                    Message::NotifyPresetColor(kind, rgb),
                ));
            }

            let mut label = column![text(alert_kind_label(kind)).size(14)].spacing(2);
            if let Some(error) = &error {
                label = label.push(text(error.clone()).size(11).color(C_NEGATIVE));
            }

            color_rows.push(
                row![
                    container(Space::new())
                        .width(Length::Fixed(28.0))
                        .height(Length::Fixed(28.0))
                        .style(swatch_style(iced_color(current))),
                    label.width(Length::Fixed(120.0)),
                    text_input("#RRGGBB", &self.notify_hex_inputs[index])
                        .on_input(move |value| Message::NotifyHexChanged(kind, value))
                        .on_submit(Message::NotifyHexSubmitted(kind))
                        .padding([6, 10])
                        .size(13)
                        .font(Font::MONOSPACE)
                        .width(Length::Fixed(110.0))
                        .style(input_style(error.is_some())),
                    Space::new().width(Length::Fill),
                    presets,
                ]
                .spacing(12)
                .align_y(Alignment::Center)
                .into(),
            );
        }

        let colors = column![
            section_label("Alert colors"),
            list_panel(color_rows),
            text("Press Enter to save a typed color.")
                .size(12)
                .color(C_FAINT),
        ]
        .spacing(10);

        content
            .push(panel(master))
            .push(harnesses)
            .push(colors)
            .into()
    }

    fn about_page(&self) -> Element<'_, Message> {
        let mut content = column![title_row("About", None)].spacing(24);
        if let Some(notice) = self.notice_view() {
            content = content.push(notice);
        }

        let config_path = config::config_file()
            .map(|path| path.display().to_string())
            .unwrap_or_else(|| "unavailable".to_string());

        let intro = panel(
            column![
                row![
                    image(self.logo.clone()).width(48).height(48),
                    column![
                        text("HuskyNext").size(18).font(bold()),
                        text(format!("Version {VERSION}")).size(12).color(C_FAINT),
                    ]
                    .spacing(2),
                ]
                .spacing(14)
                .align_y(Alignment::Center),
                text("A free lighting controller for the Husky Sled keyboard. It is not affiliated with Husky: the protocol was worked out by reverse engineering and may differ between models or firmware revisions.")
                    .size(13)
                    .color(C_MUTED),
            ]
            .spacing(16),
        );

        let details = column![
            section_label("Details"),
            list_panel(vec![
                key_value("Configuration file", config_path, true),
                key_value("Output report", "ID 0x04 · 64 bytes".to_string(), false),
                key_value("Effects", format!("{}", Effect::ALL.len()), false),
                key_value("Brightness", "5 levels".to_string(), false),
                key_value("Speed", "5 levels".to_string(), false),
                key_value(
                    "Identification color",
                    format!("{} at 100%", CONNECTION_TEST_COLOR.to_hex()),
                    false,
                ),
            ]),
        ]
        .spacing(10);

        content.push(intro).push(details).into()
    }

    fn notice_view(&self) -> Option<Element<'_, Message>> {
        let notice = self.notice.as_ref()?;
        let color = notice.kind.color();

        let mut body = column![text(notice.title.clone()).size(13).font(bold())].spacing(3);
        if let Some(detail) = &notice.detail {
            body = body.push(
                text(detail.clone())
                    .size(12)
                    .color(C_MUTED)
                    .width(Length::Fill),
            );
        }

        Some(
            container(
                row![
                    container(dot(color)).padding(Padding::ZERO.top(5)),
                    body.width(Length::Fill),
                    button(text("Dismiss").size(12))
                        .padding([3, 8])
                        .style(ghost_button)
                        .on_press(Message::DismissNotice),
                ]
                .spacing(10)
                .align_y(Alignment::Start),
            )
            .padding([10, 12])
            .width(Length::Fill)
            .style(move |_| notice_style(color))
            .into(),
        )
    }
}

impl Default for App {
    fn default() -> Self {
        Self::new()
    }
}

pub fn run() -> iced::Result {
    iced::application(App::new, App::update, App::view)
        .title("HuskyNext — Husky Sled")
        .theme(App::theme)
        .subscription(App::subscription)
        .antialiasing(true)
        .window(window_settings())
        .run()
}

fn window_settings() -> window::Settings {
    let mut settings = window::Settings {
        size: Size::new(1060.0, 760.0),
        // Narrower windows wrap the effect labels and the preview summary.
        min_size: Some(Size::new(1000.0, 640.0)),
        ..window::Settings::default()
    };

    apply_linux_application_id(&mut settings);

    settings
}

#[cfg(target_os = "linux")]
fn apply_linux_application_id(settings: &mut window::Settings) {
    settings.platform_specific.application_id = "huskynext".to_string();
}

#[cfg(not(target_os = "linux"))]
fn apply_linux_application_id(_settings: &mut window::Settings) {}

#[derive(Debug, Clone, Copy)]
struct ColorPicker {
    hsv: Hsv,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PickerDrag {
    Square,
    Hue,
}

#[derive(Debug, Default)]
struct ColorPickerState {
    drag: Option<PickerDrag>,
}

impl ColorPicker {
    fn color_at(&self, drag: PickerDrag, point: Point) -> Hsv {
        match drag {
            PickerDrag::Square => Hsv {
                h: self.hsv.h,
                s: (point.x / PICKER_SIZE).clamp(0.0, 1.0),
                v: (1.0 - point.y / PICKER_SIZE).clamp(0.0, 1.0),
            },
            PickerDrag::Hue => Hsv {
                h: ((point.x / PICKER_SIZE).clamp(0.0, 1.0) * 360.0).min(359.9),
                s: self.hsv.s,
                v: self.hsv.v,
            },
        }
    }
}

impl canvas::Program<Message> for ColorPicker {
    type State = ColorPickerState;

    fn update(
        &self,
        state: &mut Self::State,
        event: &canvas::Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<canvas::Action<Message>> {
        let local = cursor.position_from(Point::new(bounds.x, bounds.y));

        match event {
            canvas::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                let point = local?;
                let drag = if picker_square().contains(point) {
                    PickerDrag::Square
                } else if picker_hue().contains(point) {
                    PickerDrag::Hue
                } else {
                    return None;
                };

                state.drag = Some(drag);
                Some(
                    canvas::Action::publish(Message::PickerColor(self.color_at(drag, point)))
                        .and_capture(),
                )
            }
            canvas::Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                let drag = state.drag?;
                let point = local?;

                Some(
                    canvas::Action::publish(Message::PickerColor(self.color_at(drag, point)))
                        .and_capture(),
                )
            }
            canvas::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => state
                .drag
                .take()
                .map(|_| canvas::Action::publish(Message::PickerReleased).and_capture()),
            canvas::Event::Mouse(mouse::Event::CursorLeft) => state
                .drag
                .take()
                .map(|_| canvas::Action::publish(Message::PickerReleased).and_capture()),
            _ => None,
        }
    }

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &iced::Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let square = picker_square();
        let hue = picker_hue();
        let edge = canvas::Stroke::default()
            .with_color(Color::from_rgba(1.0, 1.0, 1.0, 0.12))
            .with_width(1.0);

        let hue_color = iced_color(
            Hsv {
                h: self.hsv.h,
                s: 1.0,
                v: 1.0,
            }
            .to_rgb(),
        );

        frame.fill_rectangle(square.position(), square.size(), hue_color);

        let white_to_clear = canvas::gradient::Linear::new(
            Point::new(square.x, square.y),
            Point::new(square.x + square.width, square.y),
        )
        .add_stop(0.0, Color::WHITE)
        .add_stop(1.0, Color::from_rgba(1.0, 1.0, 1.0, 0.0));
        frame.fill_rectangle(square.position(), square.size(), white_to_clear);

        let clear_to_black = canvas::gradient::Linear::new(
            Point::new(square.x, square.y),
            Point::new(square.x, square.y + square.height),
        )
        .add_stop(0.0, Color::from_rgba(0.0, 0.0, 0.0, 0.0))
        .add_stop(1.0, Color::BLACK);
        frame.fill_rectangle(square.position(), square.size(), clear_to_black);
        frame.stroke_rectangle(square.position(), square.size(), edge);

        let mut hue_gradient = canvas::gradient::Linear::new(
            Point::new(hue.x, hue.y + hue.height / 2.0),
            Point::new(hue.x + hue.width, hue.y + hue.height / 2.0),
        );
        for index in 0..=6 {
            hue_gradient = hue_gradient.add_stop(
                index as f32 / 6.0,
                iced_color(
                    Hsv {
                        h: index as f32 * 60.0,
                        s: 1.0,
                        v: 1.0,
                    }
                    .to_rgb(),
                ),
            );
        }
        frame.fill_rectangle(hue.position(), hue.size(), hue_gradient);
        frame.stroke_rectangle(hue.position(), hue.size(), edge);

        let marker = Point::new(
            square.x + self.hsv.s * square.width,
            square.y + (1.0 - self.hsv.v) * square.height,
        );
        frame.stroke(
            &canvas::Path::circle(marker, 7.0),
            canvas::Stroke::default()
                .with_color(Color::from_rgba(0.0, 0.0, 0.0, 0.6))
                .with_width(3.0),
        );
        frame.stroke(
            &canvas::Path::circle(marker, 6.0),
            canvas::Stroke::default()
                .with_color(Color::WHITE)
                .with_width(2.0),
        );

        let hue_x = (self.hsv.h / 360.0).clamp(0.0, 1.0);
        let hue_marker = Rectangle::new(
            Point::new(hue.x + hue_x * hue.width - 3.0, hue.y - 3.0),
            Size::new(6.0, hue.height + 6.0),
        );
        frame.fill(
            &canvas::Path::rounded_rectangle(hue_marker.position(), hue_marker.size(), 2.0.into()),
            Color::WHITE,
        );
        frame.stroke(
            &canvas::Path::rounded_rectangle(hue_marker.position(), hue_marker.size(), 2.0.into()),
            canvas::Stroke::default()
                .with_color(Color::from_rgba(0.0, 0.0, 0.0, 0.6))
                .with_width(1.0),
        );

        vec![frame.into_geometry()]
    }

    fn mouse_interaction(
        &self,
        state: &Self::State,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> mouse::Interaction {
        if state.drag.is_some() {
            return mouse::Interaction::Grabbing;
        }

        let local = cursor.position_from(Point::new(bounds.x, bounds.y));
        if local
            .is_some_and(|point| picker_square().contains(point) || picker_hue().contains(point))
        {
            mouse::Interaction::Crosshair
        } else {
            mouse::Interaction::None
        }
    }
}

fn picker_square() -> Rectangle {
    Rectangle::new(Point::new(0.0, 0.0), Size::new(PICKER_SIZE, PICKER_SIZE))
}

fn picker_hue() -> Rectangle {
    Rectangle::new(
        Point::new(0.0, PICKER_SIZE + HUE_GAP),
        Size::new(PICKER_SIZE, HUE_HEIGHT),
    )
}

/// A drawing of the Husky Sled (TKL, ABNT2) lit with the current state.
///
/// Animated effects are approximations made from the effect names; the firmware's exact
/// patterns are not documented.
#[derive(Debug, Clone, Copy)]
struct KeyboardPreview {
    color: Rgb,
    brightness: u8,
    speed: u8,
    effect: Effect,
    /// Seconds since the preview clock started.
    time: f32,
}

fn effect_is_animated(effect: Effect) -> bool {
    !matches!(effect, Effect::Static | Effect::Off)
}

/// Animation rate multiplier for each speed level (1 = slowest, 5 = fastest).
fn speed_pace(speed: u8) -> f32 {
    match speed {
        0 | 1 => 0.45,
        2 => 0.65,
        3 => 0.9,
        4 => 1.2,
        _ => 1.6,
    }
}

static KEYBOARD: LazyLock<Vec<KeySlot>> = LazyLock::new(keyboard_layout);

const KEYBOARD_CENTER: (f32, f32) = (KEYBOARD_UNITS_WIDE / 2.0, KEYBOARD_UNITS_HIGH / 2.0);
/// Seconds between simulated key presses for the reactive effects.
const PRESS_INTERVAL: f32 = 0.3;
/// How long a key press stays visible, in effect seconds (scaled by the speed).
const PRESS_FADE: f32 = 1.0;
const BLOOM_FADE: f32 = 1.6;

/// A key press simulated so the reactive effects show something without typing.
#[derive(Debug, Clone, Copy)]
struct Press {
    key: usize,
    x: f32,
    y: f32,
    /// Seconds since the press, already scaled by the speed.
    age: f32,
}

fn simulated_presses(keys: &[KeySlot], time: f32, pace: f32) -> Vec<Press> {
    let window = BLOOM_FADE / pace;
    let latest = (time / PRESS_INTERVAL).floor() as i64;
    let count = (window / PRESS_INTERVAL).ceil() as i64 + 1;

    (latest - count..=latest)
        .filter(|step| *step >= 0)
        .filter_map(|step| {
            let age = time - step as f32 * PRESS_INTERVAL;
            if !(0.0..window).contains(&age) {
                return None;
            }
            let key = (noise(step as u32) * keys.len() as f32) as usize % keys.len();
            let (x, y) = keys[key].center();
            Some(Press {
                key,
                x,
                y,
                age: age * pace,
            })
        })
        .collect()
}

/// A stable pseudo-random value in `0.0..1.0` for a seed.
fn noise(seed: u32) -> f32 {
    let mut value = seed.wrapping_mul(0x9E37_79B9) ^ 0x85EB_CA6B;
    value ^= value >> 16;
    value = value.wrapping_mul(0x7FEB_352D);
    value ^= value >> 15;
    value = value.wrapping_mul(0x846C_A68B);
    value ^= value >> 16;
    (value >> 8) as f32 / (1u32 << 24) as f32
}

fn hue_color(hue: f32) -> Color {
    iced_color(
        Hsv {
            h: hue.rem_euclid(360.0),
            s: 1.0,
            v: 1.0,
        }
        .to_rgb(),
    )
}

/// 1.0 on a ring of `radius`, fading to 0.0 at `width` away from it.
fn ring(distance: f32, radius: f32, width: f32) -> f32 {
    (1.0 - (distance - radius).abs() / width).clamp(0.0, 1.0)
}

fn strongest(presses: &[Press], light: impl Fn(&Press) -> f32) -> f32 {
    presses.iter().map(light).fold(0.0, f32::max)
}

/// The color and intensity (0.0–1.0) of one key at the current moment of an effect.
fn key_light(
    effect: Effect,
    base: Color,
    time: f32,
    pace: f32,
    presses: &[Press],
    index: usize,
    key: &KeySlot,
) -> (Color, f32) {
    let (x, y) = key.center();
    let t = time * pace;
    let seed = index as u32;
    let (center_x, center_y) = KEYBOARD_CENTER;
    let from_center = (x - center_x).hypot(y - center_y);

    match effect {
        Effect::Off => (base, 0.0),
        Effect::Static => (base, 1.0),
        // A rainbow moving across the keyboard from left to right.
        Effect::Wave => (hue_color(x * 20.0 - t * 120.0), 1.0),
        // The color sweeps in from the left, then out the same way.
        Effect::Blinds => {
            let cycle = (t * 0.35).rem_euclid(2.0);
            let front = cycle.fract() * (KEYBOARD_UNITS_WIDE + 2.0) - 1.0;
            let covered = (front - x + 0.5).clamp(0.0, 1.0);
            (base, if cycle < 1.0 { covered } else { 1.0 - covered })
        }
        // Rainbow rings spreading out from the center.
        Effect::Diffusion => (hue_color(from_center * 25.0 - t * 150.0), 1.0),
        // The whole keyboard cycles through the spectrum.
        Effect::Neon => (hue_color(t * 60.0), 1.0),
        Effect::Breathing => (base, 0.5 - 0.5 * (t * std::f32::consts::TAU / 2.5).cos()),
        // Pressed keys light up and fade.
        Effect::Reactive => (
            base,
            strongest(presses, |press| {
                if press.key == index {
                    1.0 - press.age / PRESS_FADE
                } else {
                    0.0
                }
            }),
        ),
        // Random keys flash and fade like drops.
        Effect::Raindrop => {
            let period = 2.5 + noise(seed) * 4.0;
            let phase = (t + noise(seed ^ 0xA5A5) * period).rem_euclid(period);
            (base, if phase < 0.9 { 1.0 - phase / 0.9 } else { 0.0 })
        }
        // A press lights its row, spreading sideways from the key.
        Effect::LineReactive => (
            base,
            strongest(presses, |press| {
                if (y - press.y).abs() < 0.5 && press.age < PRESS_FADE {
                    let reach = press.age * 12.0;
                    (reach - (x - press.x).abs() + 0.5).clamp(0.0, 1.0)
                        * (1.0 - press.age / PRESS_FADE)
                } else {
                    0.0
                }
            }),
        ),
        // Random keys twinkle on and off.
        Effect::Starry => {
            let period = 1.5 + noise(seed) * 2.5;
            let phase = (t + noise(seed ^ 0x5A5A) * period).rem_euclid(period);
            let twinkle = if phase < 0.6 {
                (std::f32::consts::PI * phase / 0.6).sin()
            } else {
                0.0
            };
            (base, twinkle)
        }
        // A ring opens out from each press.
        Effect::Blooming => (
            base,
            strongest(presses, |press| {
                let distance = (x - press.x).hypot(y - press.y);
                ring(distance, press.age * 7.0, 0.9) * (1.0 - press.age / BLOOM_FADE).max(0.0)
            }),
        ),
        // A rainbow falling from the top row to the bottom.
        Effect::Cascade => (hue_color(y * 50.0 - t * 120.0), 1.0),
        // A rainbow turning around the center of the keyboard.
        Effect::Rainbow => (
            hue_color((y - center_y).atan2(x - center_x).to_degrees() + t * 90.0),
            1.0,
        ),
        // Every key in its own color, drifting through the spectrum.
        Effect::Cartoon => (
            hue_color(noise(seed) * 360.0 + t * 40.0 * (0.5 + noise(seed ^ 0x3C3C))),
            1.0,
        ),
        // Drops falling down each column with a fading tail.
        Effect::RainScene => {
            let column = x.floor().max(0.0) as u32;
            let span = KEYBOARD_UNITS_HIGH + 3.0;
            let velocity = 3.0 + noise(column + 100) * 3.0;
            let head = (t * velocity + noise(column + 200) * span).rem_euclid(span) - 1.5;
            let tail = head - y;
            (
                base,
                if (0.0..2.5).contains(&tail) {
                    1.0 - tail / 2.5
                } else {
                    0.0
                },
            )
        }
        // A bar of light sweeping left and right.
        Effect::Scan => {
            let sweep = (t * 0.5).rem_euclid(2.0);
            let progress = if sweep < 1.0 { sweep } else { 2.0 - sweep };
            let position = progress * (KEYBOARD_UNITS_WIDE + 2.0) - 1.0;
            (base, (1.0 - (x - position).abs() / 1.6).clamp(0.0, 1.0))
        }
        // Everything lit; pressed keys go dark and light up again.
        Effect::SingleOff => (
            base,
            1.0 - strongest(presses, |press| {
                if press.key == index {
                    1.0 - press.age / PRESS_FADE
                } else {
                    0.0
                }
            }),
        ),
        // A slow, diagonal flow through part of the spectrum.
        Effect::Flow => (hue_color((x + y) * 8.0 - t * 60.0), 1.0),
    }
}

fn uses_presses(effect: Effect) -> bool {
    matches!(
        effect,
        Effect::Reactive | Effect::LineReactive | Effect::Blooming | Effect::SingleOff
    )
}

/// One key slot in key units: its bounding box, and whether it is the L-shaped ISO Enter.
#[derive(Debug, Clone, Copy)]
struct KeySlot {
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    iso_enter: bool,
}

impl KeySlot {
    fn center(&self) -> (f32, f32) {
        (self.x + self.width / 2.0, self.y + self.height / 2.0)
    }

    /// The key outline, inset by `inset` pixels from its slot.
    fn path(&self, origin: Point, unit: f32, inset: f32, radius: f32) -> canvas::Path {
        let left = origin.x + self.x * unit;
        let top = origin.y + self.y * unit;

        if !self.iso_enter {
            return canvas::Path::rounded_rectangle(
                Point::new(left + inset, top + inset),
                Size::new(
                    self.width * unit - 2.0 * inset,
                    self.height * unit - 2.0 * inset,
                ),
                radius.into(),
            );
        }

        // The upper part spans the whole width; the lower part starts a quarter unit in.
        let right = left + self.width * unit - inset;
        let bottom = top + self.height * unit - inset;
        let step_x = left + 0.25 * unit + inset;
        let step_y = top + unit - inset;
        let corners = [
            Point::new(left + inset, top + inset),
            Point::new(right, top + inset),
            Point::new(right, bottom),
            Point::new(step_x, bottom),
            Point::new(step_x, step_y),
            Point::new(left + inset, step_y),
        ];

        canvas::Path::new(|builder| {
            let last = corners[corners.len() - 1];
            builder.move_to(Point::new(
                (last.x + corners[0].x) / 2.0,
                (last.y + corners[0].y) / 2.0,
            ));
            for index in 0..corners.len() {
                let next = corners[(index + 1) % corners.len()];
                builder.arc_to(corners[index], next, radius);
            }
            builder.close();
        })
    }
}

const KEYBOARD_UNITS_WIDE: f32 = 18.25;
const KEYBOARD_UNITS_HIGH: f32 = 6.25;
const CASE_MARGIN_UNITS: f32 = 0.4;

fn keyboard_layout() -> Vec<KeySlot> {
    fn slot(x: f32, y: f32, width: f32) -> KeySlot {
        KeySlot {
            x,
            y,
            width,
            height: 1.0,
            iso_enter: false,
        }
    }

    fn push_row(keys: &mut Vec<KeySlot>, y: f32, widths: &[f32]) {
        let mut x = 0.0;
        for &width in widths {
            keys.push(slot(x, y, width));
            x += width;
        }
    }

    let mut keys = Vec::with_capacity(90);

    // Function row: Esc, then F1–F4, F5–F8 and F9–F12 in groups.
    keys.push(slot(0.0, 0.0, 1.0));
    for group in 0..3 {
        let start = 2.0 + group as f32 * 4.5;
        for index in 0..4 {
            keys.push(slot(start + index as f32, 0.0, 1.0));
        }
    }

    let top = 1.25;
    let mut number_row = vec![1.0; 13];
    number_row.push(2.0);
    push_row(&mut keys, top, &number_row);

    let mut tab_row = vec![1.5];
    tab_row.extend([1.0; 12]);
    push_row(&mut keys, top + 1.0, &tab_row);

    // ISO Enter: one L-shaped key spanning the tab and home rows.
    keys.push(KeySlot {
        x: 13.5,
        y: top + 1.0,
        width: 1.5,
        height: 2.0,
        iso_enter: true,
    });

    let mut home_row = vec![1.75];
    home_row.extend([1.0; 12]);
    push_row(&mut keys, top + 2.0, &home_row);

    let mut shift_row = vec![1.25];
    shift_row.extend([1.0; 12]);
    shift_row.push(1.75);
    push_row(&mut keys, top + 3.0, &shift_row);

    push_row(
        &mut keys,
        top + 4.0,
        &[1.25, 1.25, 1.25, 6.25, 1.25, 1.25, 1.25, 1.25],
    );

    // Navigation cluster and arrows.
    let nav = 15.25;
    for column in 0..3 {
        let x = nav + column as f32;
        keys.push(slot(x, 0.0, 1.0));
        keys.push(slot(x, top, 1.0));
        keys.push(slot(x, top + 1.0, 1.0));
        keys.push(slot(x, top + 4.0, 1.0));
    }
    keys.push(slot(nav + 1.0, top + 3.0, 1.0));

    keys
}

fn mix(from: Color, to: Color, amount: f32) -> Color {
    let amount = amount.clamp(0.0, 1.0);
    Color::from_rgb(
        from.r + (to.r - from.r) * amount,
        from.g + (to.g - from.g) * amount,
        from.b + (to.b - from.b) * amount,
    )
}

impl canvas::Program<Message> for KeyboardPreview {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &iced::Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());

        let total_width = KEYBOARD_UNITS_WIDE + 2.0 * CASE_MARGIN_UNITS;
        let total_height = KEYBOARD_UNITS_HIGH + 2.0 * CASE_MARGIN_UNITS;
        let unit = (bounds.width / total_width).min(bounds.height / total_height);
        let origin = Point::new(
            (bounds.width - total_width * unit) / 2.0,
            (bounds.height - total_height * unit) / 2.0,
        );

        // Perceived intensity: the lowest non-zero level stays clearly visible.
        let level = if self.effect == Effect::Off || self.brightness == 0 {
            0.0
        } else {
            let fraction =
                f32::from(self.brightness.min(MAX_BRIGHTNESS)) / f32::from(MAX_BRIGHTNESS);
            0.3 + 0.7 * fraction
        };
        let base = iced_color(self.color);
        let pace = speed_pace(self.speed);
        let keys = &*KEYBOARD;
        let presses = if uses_presses(self.effect) {
            simulated_presses(keys, self.time, pace)
        } else {
            Vec::new()
        };

        frame.fill(
            &canvas::Path::rounded_rectangle(
                origin,
                Size::new(total_width * unit, total_height * unit),
                (unit * 0.3).into(),
            ),
            C_CASE,
        );

        let keys_origin = Point::new(
            origin.x + CASE_MARGIN_UNITS * unit,
            origin.y + CASE_MARGIN_UNITS * unit,
        );
        let gap = unit * 0.11;

        for (index, key) in keys.iter().enumerate() {
            let (light, intensity) =
                key_light(self.effect, base, self.time, pace, &presses, index, key);
            let lit = (level * intensity).clamp(0.0, 1.0);

            if lit > 0.01 {
                frame.fill(
                    &key.path(keys_origin, unit, 0.0, unit * 0.04),
                    Color {
                        a: 0.7 * lit,
                        ..light
                    },
                );
            }

            frame.fill(
                &key.path(keys_origin, unit, gap, unit * 0.1),
                mix(C_KEYCAP, light, 0.12 * lit),
            );

            frame.fill_rectangle(
                Point::new(
                    keys_origin.x + (key.x + 0.24) * unit,
                    keys_origin.y + (key.y + 0.24) * unit,
                ),
                Size::new(unit * 0.26, (unit * 0.07).max(1.0)),
                mix(C_LEGEND_UNLIT, light, (lit * 1.4).min(1.0)),
            );
        }

        vec![frame.into_geometry()]
    }
}

fn title_row<'a>(title: &'a str, trailing: Option<Element<'a, Message>>) -> Element<'a, Message> {
    let mut title_row = row![
        text(title).size(22).font(bold()),
        Space::new().width(Length::Fill)
    ]
    .spacing(12)
    .height(Length::Fixed(34.0))
    .align_y(Alignment::Center);

    if let Some(trailing) = trailing {
        title_row = title_row.push(trailing);
    }

    title_row.into()
}

fn section_label(label: &'static str) -> Element<'static, Message> {
    text(label).size(13).font(bold()).color(C_MUTED).into()
}

fn effect_grid(selected: Effect) -> Element<'static, Message> {
    let mut grid = column![].spacing(6);

    for chunk in Effect::ALL.chunks(EFFECT_COLUMNS) {
        let mut grid_row = row![].spacing(6);
        for effect in chunk.iter().copied() {
            grid_row = grid_row.push(effect_button(effect, selected));
        }

        for _ in chunk.len()..EFFECT_COLUMNS {
            grid_row = grid_row.push(Space::new().width(Length::Fill));
        }

        grid = grid.push(grid_row);
    }

    grid.into()
}

fn effect_button(effect: Effect, selected: Effect) -> Element<'static, Message> {
    let is_selected = effect == selected;

    button(
        text(effect.label())
            .size(13)
            .align_x(Alignment::Center)
            .width(Length::Fill),
    )
    .padding([8, 6])
    .width(Length::Fill)
    .style(move |_, status| choice_style(is_selected, status))
    .on_press(Message::EffectSelected(effect))
    .into()
}

fn segmented(
    options: Vec<(String, u8)>,
    selected: u8,
    on_select: fn(u8) -> Message,
) -> Element<'static, Message> {
    let mut track = row![].spacing(2);

    for (label, value) in options {
        let active = value == selected;
        track = track.push(
            button(
                text(label)
                    .size(13)
                    .align_x(Alignment::Center)
                    .width(Length::Fill),
            )
            .padding([7, 6])
            .width(Length::Fill)
            .style(move |_, status| segment_style(active, status))
            .on_press(on_select(value)),
        );
    }

    container(track)
        .padding(3)
        .width(Length::Fill)
        .style(track_style)
        .into()
}

fn speed_label(level: u8) -> &'static str {
    match level {
        0 | 1 => "Slowest",
        2 => "Slow",
        3 => "Medium",
        4 => "Fast",
        _ => "Fastest",
    }
}

fn preset_button(rgb: Rgb, selected: bool, message: Message) -> Element<'static, Message> {
    let color = iced_color(rgb);

    button("")
        .width(Length::Fixed(24.0))
        .height(Length::Fixed(24.0))
        .style(move |_, status| preset_style(color, selected, status))
        .on_press(message)
        .into()
}

fn field<'a>(
    label: &'a str,
    placeholder: &'a str,
    value: &'a str,
    on_input: impl Fn(String) -> Message + 'a,
) -> Element<'a, Message> {
    column![
        text(label).size(12).color(C_MUTED),
        text_input(placeholder, value)
            .on_input(on_input)
            .on_submit(Message::ManualConnect)
            .padding([8, 10])
            .size(13)
            .font(Font::MONOSPACE)
            .style(input_style(false)),
    ]
    .spacing(6)
    .width(Length::Fill)
    .into()
}

fn harness_index(harness: Harness) -> usize {
    match harness {
        Harness::OpenCode => 0,
        Harness::Antigravity => 1,
        Harness::ClaudeCode => 2,
        Harness::Codex => 3,
        Harness::Cursor => 4,
    }
}

fn alert_kind_index(kind: AlertKind) -> usize {
    match kind {
        AlertKind::Complete => 0,
        AlertKind::Attention => 1,
        AlertKind::Error => 2,
    }
}

fn alert_kind_label(kind: AlertKind) -> &'static str {
    match kind {
        AlertKind::Complete => "Complete",
        AlertKind::Attention => "Attention",
        AlertKind::Error => "Error",
    }
}

fn nav_button(label: &'static str, page: Page, current: Page) -> Element<'static, Message> {
    let active = page == current;

    button(text(label).size(14))
        .padding([7, 12])
        .width(Length::Fill)
        .style(move |_, status| nav_style(active, status))
        .on_press(Message::Navigate(page))
        .into()
}

fn panel<'a>(content: impl Into<Element<'a, Message>>) -> Container<'a, Message> {
    container(content)
        .padding([14, 16])
        .width(Length::Fill)
        .style(panel_style)
}

/// A single panel whose rows are separated by 1px rules.
fn list_panel<'a>(rows: Vec<Element<'a, Message>>) -> Element<'a, Message> {
    let mut list = column![];

    for (index, content) in rows.into_iter().enumerate() {
        if index > 0 {
            list = list.push(rule());
        }
        list = list.push(container(content).padding([10, 16]).width(Length::Fill));
    }

    container(list)
        .width(Length::Fill)
        .style(panel_style)
        .into()
}

fn tag(label: &'static str) -> Element<'static, Message> {
    container(text(label).size(11).color(C_MUTED))
        .padding([2, 6])
        .style(|_| ContainerStyle {
            background: Some(Background::Color(C_RAISED)),
            border: Border {
                radius: 4.0.into(),
                ..Border::default()
            },
            ..ContainerStyle::default()
        })
        .into()
}

fn dot(color: Color) -> Element<'static, Message> {
    container(Space::new())
        .width(Length::Fixed(8.0))
        .height(Length::Fixed(8.0))
        .style(move |_| ContainerStyle {
            background: Some(Background::Color(color)),
            border: Border {
                radius: 4.0.into(),
                ..Border::default()
            },
            ..ContainerStyle::default()
        })
        .into()
}

fn rule<'a>() -> Element<'a, Message> {
    container(Space::new())
        .width(Length::Fill)
        .height(Length::Fixed(1.0))
        .style(|_| ContainerStyle {
            background: Some(Background::Color(C_BORDER)),
            ..ContainerStyle::default()
        })
        .into()
}

fn vertical_rule<'a>() -> Element<'a, Message> {
    container(Space::new())
        .width(Length::Fixed(1.0))
        .height(Length::Fill)
        .style(|_| ContainerStyle {
            background: Some(Background::Color(C_BORDER)),
            ..ContainerStyle::default()
        })
        .into()
}

fn key_value(key: &'static str, value: String, monospace: bool) -> Element<'static, Message> {
    row![
        text(key)
            .size(13)
            .color(C_MUTED)
            .width(Length::Fixed(170.0)),
        text(value)
            .size(13)
            .font(if monospace {
                Font::MONOSPACE
            } else {
                Font::DEFAULT
            })
            .color(C_TEXT)
            .width(Length::Fill),
    ]
    .spacing(12)
    .into()
}

fn udev_section<'a>() -> Element<'a, Message> {
    column![
        section_label("Linux permissions"),
        panel(
            column![
                text("If you see “permission denied”, create /etc/udev/rules.d/99-huskynext.rules with the rule below. Replace the IDs with your keyboard's if needed.")
                    .size(12)
                    .color(C_MUTED),
                container(
                    text("SUBSYSTEM==\"usb\", ATTRS{idVendor}==\"0c45\", ATTRS{idProduct}==\"8501\", TAG+=\"uaccess\"\nSUBSYSTEM==\"hidraw\", ATTRS{idVendor}==\"0c45\", ATTRS{idProduct}==\"8501\", TAG+=\"uaccess\"")
                        .size(12)
                        .font(Font::MONOSPACE)
                        .color(C_TEXT)
                )
                .padding([10, 12])
                .width(Length::Fill)
                .style(|_| ContainerStyle {
                    background: Some(Background::Color(C_BG)),
                    border: Border {
                        color: C_BORDER,
                        width: 1.0,
                        radius: 6.0.into(),
                    },
                    ..ContainerStyle::default()
                }),
                text("Then run sudo udevadm control --reload-rules && sudo udevadm trigger and reconnect the keyboard. TAG+=\"uaccess\" grants access to the active session only, without opening the device to every user.")
                    .size(12)
                    .color(C_MUTED),
            ]
            .spacing(10),
        ),
    ]
    .spacing(10)
    .into()
}

fn device_error_notice(title: &str, error: &DeviceError) -> Notice {
    let mut notice = Notice::error(title.to_string()).with_detail(error.to_string());
    if let Some(hint) = error.user_hint() {
        notice = notice.with_detail(format!("{error}\n\n{hint}"));
    }
    notice
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ManualDeviceError {
    title: &'static str,
    detail: Option<&'static str>,
}

impl ManualDeviceError {
    const fn new(title: &'static str) -> Self {
        Self {
            title,
            detail: None,
        }
    }

    const fn with_detail(self, detail: &'static str) -> Self {
        Self {
            title: self.title,
            detail: Some(detail),
        }
    }
}

fn parse_manual_device(
    vid: &str,
    pid: &str,
    iface: &str,
    usage: &str,
) -> Result<DeviceConfig, ManualDeviceError> {
    let Some(vendor_id) = parse_hex_u16(vid) else {
        return Err(ManualDeviceError::new("Invalid Vendor ID")
            .with_detail("Use hexadecimal, such as 0C45."));
    };
    let Some(product_id) = parse_hex_u16(pid) else {
        return Err(ManualDeviceError::new("Invalid Product ID")
            .with_detail("Use hexadecimal, such as 8501."));
    };
    if vendor_id == 0 || product_id == 0 {
        return Err(ManualDeviceError::new("VID and PID must not be zero"));
    }

    let interface_number = match iface.trim() {
        "" => None,
        value => match value.parse::<i32>() {
            Ok(value) if value >= 0 => Some(value),
            _ => {
                return Err(ManualDeviceError::new("Invalid interface")
                    .with_detail("Enter a non-negative integer or leave it blank."));
            }
        },
    };

    let usage_page = match usage.trim() {
        "" => None,
        value => match parse_hex_u16(value) {
            Some(value) => Some(value),
            None => {
                return Err(ManualDeviceError::new("Invalid usage page")
                    .with_detail("Use hexadecimal, such as FF1C, or leave it blank."));
            }
        },
    };

    Ok(DeviceConfig {
        vendor_id,
        product_id,
        interface_number,
        usage_page,
    })
}

fn parse_hex_u16(value: &str) -> Option<u16> {
    let value = value.trim();
    let value = value
        .strip_prefix("0x")
        .or_else(|| value.strip_prefix("0X"))
        .unwrap_or(value);
    u16::from_str_radix(value, 16).ok()
}

fn iced_color(rgb: Rgb) -> Color {
    Color::from_rgb8(rgb.r, rgb.g, rgb.b)
}

fn bold() -> Font {
    Font {
        weight: iced::font::Weight::Bold,
        ..Font::DEFAULT
    }
}

fn with_alpha(color: Color, alpha: f32) -> Color {
    Color { a: alpha, ..color }
}

fn panel_style(_theme: &Theme) -> ContainerStyle {
    ContainerStyle {
        background: Some(Background::Color(C_SURFACE)),
        border: Border {
            color: C_BORDER,
            width: 1.0,
            radius: 8.0.into(),
        },
        ..ContainerStyle::default()
    }
}

fn track_style(_theme: &Theme) -> ContainerStyle {
    ContainerStyle {
        background: Some(Background::Color(C_SURFACE)),
        border: Border {
            color: C_BORDER,
            width: 1.0,
            radius: 8.0.into(),
        },
        ..ContainerStyle::default()
    }
}

fn swatch_style(color: Color) -> impl Fn(&Theme) -> ContainerStyle {
    move |_| ContainerStyle {
        background: Some(Background::Color(color)),
        border: Border {
            color: with_alpha(Color::WHITE, 0.14),
            width: 1.0,
            radius: 6.0.into(),
        },
        ..ContainerStyle::default()
    }
}

fn nav_style(active: bool, status: ButtonStatus) -> ButtonStyle {
    let (background, text_color) = if active {
        (Some(C_ACTIVE.into()), C_TEXT)
    } else {
        match status {
            ButtonStatus::Hovered => (Some(C_RAISED.into()), C_TEXT),
            ButtonStatus::Pressed => (Some(C_ACTIVE.into()), C_TEXT),
            _ => (None, C_MUTED),
        }
    };

    ButtonStyle {
        background,
        text_color,
        border: Border {
            radius: 6.0.into(),
            ..Border::default()
        },
        ..ButtonStyle::default()
    }
}

fn choice_style(selected: bool, status: ButtonStatus) -> ButtonStyle {
    if selected {
        return ButtonStyle {
            background: Some(Background::Color(C_TEXT)),
            text_color: C_INK,
            border: Border {
                color: C_TEXT,
                width: 1.0,
                radius: 6.0.into(),
            },
            ..ButtonStyle::default()
        };
    }

    let (background, border_color) = match status {
        ButtonStatus::Hovered => (C_RAISED, C_CONTROL),
        ButtonStatus::Pressed => (C_ACTIVE, C_CONTROL),
        _ => (C_SURFACE, C_BORDER),
    };

    ButtonStyle {
        background: Some(Background::Color(background)),
        text_color: C_TEXT,
        border: Border {
            color: border_color,
            width: 1.0,
            radius: 6.0.into(),
        },
        ..ButtonStyle::default()
    }
}

fn segment_style(active: bool, status: ButtonStatus) -> ButtonStyle {
    let (background, text_color) = if active {
        (Some(Background::Color(C_TEXT)), C_INK)
    } else {
        match status {
            ButtonStatus::Hovered => (Some(Background::Color(C_RAISED)), C_TEXT),
            ButtonStatus::Pressed => (Some(Background::Color(C_ACTIVE)), C_TEXT),
            _ => (None, C_MUTED),
        }
    };

    ButtonStyle {
        background,
        text_color,
        border: Border {
            radius: 5.0.into(),
            ..Border::default()
        },
        ..ButtonStyle::default()
    }
}

fn primary_button(_theme: &Theme, status: ButtonStatus) -> ButtonStyle {
    let background = match status {
        ButtonStatus::Hovered => Color::WHITE,
        ButtonStatus::Pressed => Color::from_rgb8(0xD4, 0xD4, 0xD4),
        ButtonStatus::Disabled => C_RAISED,
        ButtonStatus::Active => C_TEXT,
    };

    ButtonStyle {
        background: Some(Background::Color(background)),
        text_color: if status == ButtonStatus::Disabled {
            C_FAINT
        } else {
            C_INK
        },
        border: Border {
            radius: 6.0.into(),
            ..Border::default()
        },
        ..ButtonStyle::default()
    }
}

fn secondary_button(_theme: &Theme, status: ButtonStatus) -> ButtonStyle {
    let background = match status {
        ButtonStatus::Hovered => Some(Background::Color(C_RAISED)),
        ButtonStatus::Pressed => Some(Background::Color(C_ACTIVE)),
        _ => None,
    };

    ButtonStyle {
        background,
        text_color: C_TEXT,
        border: Border {
            color: C_CONTROL,
            width: 1.0,
            radius: 6.0.into(),
        },
        ..ButtonStyle::default()
    }
}

fn danger_button(_theme: &Theme, status: ButtonStatus) -> ButtonStyle {
    let background = match status {
        ButtonStatus::Hovered => Some(Background::Color(with_alpha(C_NEGATIVE, 0.12))),
        ButtonStatus::Pressed => Some(Background::Color(with_alpha(C_NEGATIVE, 0.2))),
        _ => None,
    };

    ButtonStyle {
        background,
        text_color: C_NEGATIVE,
        border: Border {
            color: with_alpha(C_NEGATIVE, 0.45),
            width: 1.0,
            radius: 6.0.into(),
        },
        ..ButtonStyle::default()
    }
}

fn ghost_button(_theme: &Theme, status: ButtonStatus) -> ButtonStyle {
    let (background, text_color) = match status {
        ButtonStatus::Hovered => (Some(Background::Color(C_RAISED)), C_TEXT),
        ButtonStatus::Pressed => (Some(Background::Color(C_ACTIVE)), C_TEXT),
        _ => (None, C_MUTED),
    };

    ButtonStyle {
        background,
        text_color,
        border: Border {
            radius: 6.0.into(),
            ..Border::default()
        },
        ..ButtonStyle::default()
    }
}

fn preset_style(color: Color, selected: bool, status: ButtonStatus) -> ButtonStyle {
    let light = color.r + color.g + color.b > 2.2;
    let (border_color, border_width) = if selected {
        (
            if light {
                Color::from_rgb8(0x6B, 0x6B, 0x6B)
            } else {
                C_TEXT
            },
            2.0,
        )
    } else if status == ButtonStatus::Hovered {
        (with_alpha(Color::WHITE, 0.5), 1.0)
    } else {
        (with_alpha(Color::WHITE, 0.14), 1.0)
    };

    ButtonStyle {
        background: Some(Background::Color(color)),
        text_color: Color::TRANSPARENT,
        border: Border {
            color: border_color,
            width: border_width,
            radius: 6.0.into(),
        },
        ..ButtonStyle::default()
    }
}

fn input_style(error: bool) -> impl Fn(&Theme, InputStatus) -> InputStyle {
    move |_, status| {
        let border_color = if error {
            C_NEGATIVE
        } else {
            match status {
                InputStatus::Focused { .. } => C_MUTED,
                InputStatus::Hovered => Color::from_rgb8(0x4A, 0x4A, 0x4A),
                _ => C_CONTROL,
            }
        };

        InputStyle {
            background: Background::Color(C_BG),
            border: Border {
                color: border_color,
                width: 1.0,
                radius: 6.0.into(),
            },
            icon: C_FAINT,
            placeholder: C_FAINT,
            value: C_TEXT,
            selection: with_alpha(Color::WHITE, 0.25),
        }
    }
}

fn toggler_style(_theme: &Theme, status: TogglerStatus) -> TogglerStyle {
    let (toggled, hovered, disabled) = match status {
        TogglerStatus::Active { is_toggled } => (is_toggled, false, false),
        TogglerStatus::Hovered { is_toggled } => (is_toggled, true, false),
        TogglerStatus::Disabled { is_toggled } => (is_toggled, false, true),
    };

    let background = match (disabled, toggled, hovered) {
        (true, true, _) => with_alpha(C_POSITIVE, 0.35),
        (true, false, _) => C_RAISED,
        (false, true, _) => C_POSITIVE,
        (false, false, true) => Color::from_rgb8(0x4A, 0x4A, 0x4A),
        (false, false, false) => C_CONTROL,
    };
    let foreground = if disabled { C_FAINT } else { C_TEXT };

    TogglerStyle {
        background: Background::Color(background),
        background_border_width: 0.0,
        background_border_color: Color::TRANSPARENT,
        foreground: Background::Color(foreground),
        foreground_border_width: 0.0,
        foreground_border_color: Color::TRANSPARENT,
        text_color: Some(C_MUTED),
        border_radius: None,
        padding_ratio: 0.12,
    }
}

fn notice_style(color: Color) -> ContainerStyle {
    ContainerStyle {
        background: Some(Background::Color(C_SURFACE)),
        border: Border {
            color: with_alpha(color, 0.4),
            width: 1.0,
            radius: 8.0.into(),
        },
        ..ContainerStyle::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An app with default settings and no devices, built like `App::new` but without
    /// reading the disk, the HID bus, or the harness installations.
    fn offline_app() -> App {
        let config = Config::default();
        let state = config.keyboard_state();
        let notify_settings = NotifySettings::default();
        App {
            page: Page::Connection,
            config,
            state,
            picker_hsv: Hsv::from_rgb(state.color),
            picker_active: false,
            picker_changed: false,
            hex_input: state.color.to_hex(),
            hex_error: None,
            candidates: Vec::new(),
            // No vendor-specific candidate, so every HID device is listed.
            show_all_devices: true,
            dirty: false,
            auto_apply_paused: false,
            pending_save: false,
            save_ready_at: None,
            notice: None,
            manual_open: false,
            manual_vid: String::new(),
            manual_pid: String::new(),
            manual_iface: String::new(),
            manual_usage: String::new(),
            notify_hex_inputs: [
                notify_settings.complete_color.to_hex(),
                notify_settings.attention_color.to_hex(),
                notify_settings.error_color.to_hex(),
            ],
            notify_hex_errors: [None, None, None],
            notify_settings,
            last_saved_effect: state.effect,
            installer: None,
            harness_detected: [false; 5],
            preview_epoch: Instant::now(),
            preview_time: 0.0,
            logo: ImageHandle::from_bytes(&include_bytes!("../assets/logo.png")[..]),
        }
    }

    // Accepted toggles would write the real configuration file, so those cases exercise
    // the gate directly; rejected toggles go through `update` because they do no IO.

    #[test]
    fn alerts_master_on_is_rejected_when_saved_effect_is_not_static() {
        let mut app = offline_app();
        app.notify_settings.enabled = false;
        app.config.set_notify_settings(app.notify_settings);
        app.last_saved_effect = Effect::Rainbow;

        app.update(Message::NotifyEnabledChanged(true));

        assert!(!app.notify_settings.enabled);
        assert!(!app.config.notify_settings().enabled);
        let notice = app.notice.as_ref().expect("rejection shows a notice");
        assert_eq!(notice.title, "Alerts not turned on");
    }

    #[test]
    fn alerts_master_on_is_allowed_when_saved_effect_is_static() {
        let mut app = offline_app();
        app.last_saved_effect = Effect::Static;

        assert!(!app.reject_alert_activation(true));
        assert!(app.notice.is_none());
    }

    #[test]
    fn alerts_master_off_is_allowed_when_saved_effect_is_not_static() {
        let mut app = offline_app();
        app.notify_settings.enabled = true;
        app.last_saved_effect = Effect::Rainbow;

        assert!(!app.reject_alert_activation(false));
        assert!(app.notice.is_none());
        assert!(app.notify_settings.enabled);
    }

    #[test]
    fn harness_on_is_rejected_when_saved_effect_is_not_static() {
        let mut app = offline_app();
        app.last_saved_effect = Effect::Rainbow;

        for harness in Harness::ALL {
            app.notice = None;
            app.update(Message::HarnessToggled(harness, true));

            assert!(!app.notify_settings.harness_enabled(harness));
            assert!(!app.config.notify_settings().harness_enabled(harness));
            let notice = app.notice.as_ref().expect("rejection shows a notice");
            assert_eq!(notice.title, "Alerts not turned on");
        }
    }

    #[test]
    fn alert_gate_uses_last_saved_effect_not_pending_state() {
        let mut app = offline_app();
        app.notify_settings.enabled = false;
        app.config.set_notify_settings(app.notify_settings);
        let mut pending = app.config.keyboard_state();

        // An unsaved non-Static change does not block activation.
        app.last_saved_effect = Effect::Static;
        pending.effect = Effect::Rainbow;
        app.config.set_state(pending);
        assert!(!app.reject_alert_activation(true));

        // An unsaved Static change does not allow activation.
        app.last_saved_effect = Effect::Rainbow;
        pending.effect = Effect::Static;
        app.config.set_state(pending);
        app.update(Message::NotifyEnabledChanged(true));
        assert!(!app.notify_settings.enabled);
    }

    #[test]
    fn record_saved_effect_reads_the_config_state() {
        let mut app = offline_app();
        let mut state = app.config.keyboard_state();
        state.effect = Effect::Rainbow;
        app.config.set_state(state);
        assert_ne!(app.last_saved_effect, Effect::Rainbow);

        app.record_saved_effect();
        assert_eq!(app.last_saved_effect, Effect::Rainbow);
    }

    // `record_saved_effect` does no IO, so these cases never touch the real configuration.

    /// Sets the last saved effect, the configuration effect, and the alerts master
    /// setting explicitly, with no save pending.
    fn app_with_saved_transition(previous: Effect, next: Effect, enabled: bool) -> App {
        let mut app = offline_app();
        app.last_saved_effect = previous;
        let mut state = app.config.keyboard_state();
        state.effect = next;
        app.config.set_state(state);
        app.notify_settings.enabled = enabled;
        app.config.set_notify_settings(app.notify_settings);
        app.pending_save = false;
        app.save_ready_at = None;
        app
    }

    #[test]
    fn leaving_static_turns_alerts_off_through_pending_save() {
        let mut app = app_with_saved_transition(Effect::Static, Effect::Rainbow, true);

        app.record_saved_effect();

        assert_eq!(app.last_saved_effect, Effect::Rainbow);
        assert!(!app.notify_settings.enabled);
        assert!(!app.config.notify_settings().enabled);
        assert!(app.pending_save);
        assert!(app.save_ready_at.is_some());
    }

    #[test]
    fn leaving_static_keeps_an_earlier_save_deadline() {
        let mut app = app_with_saved_transition(Effect::Static, Effect::Rainbow, true);
        let deadline = Instant::now();
        app.save_ready_at = Some(deadline);

        app.record_saved_effect();

        assert!(app.pending_save);
        assert_eq!(app.save_ready_at, Some(deadline));
    }

    #[test]
    fn staying_static_keeps_alerts_on() {
        let mut app = app_with_saved_transition(Effect::Static, Effect::Static, true);

        app.record_saved_effect();

        assert!(app.notify_settings.enabled);
        assert!(app.config.notify_settings().enabled);
        assert!(!app.pending_save);
        assert!(app.save_ready_at.is_none());
    }

    #[test]
    fn changing_between_non_static_effects_keeps_alerts_on() {
        let mut app = app_with_saved_transition(Effect::Rainbow, Effect::Wave, true);

        app.record_saved_effect();

        assert_eq!(app.last_saved_effect, Effect::Wave);
        assert!(app.notify_settings.enabled);
        assert!(app.config.notify_settings().enabled);
        assert!(!app.pending_save);
    }

    #[test]
    fn leaving_static_with_alerts_off_keeps_them_off() {
        let mut app = app_with_saved_transition(Effect::Static, Effect::Rainbow, false);

        app.record_saved_effect();

        assert!(!app.notify_settings.enabled);
        assert!(!app.config.notify_settings().enabled);
        assert!(!app.pending_save);
    }

    #[test]
    fn returning_to_static_does_not_turn_alerts_on() {
        let mut app = app_with_saved_transition(Effect::Rainbow, Effect::Static, false);

        app.record_saved_effect();

        assert_eq!(app.last_saved_effect, Effect::Static);
        assert!(!app.notify_settings.enabled);
        assert!(!app.config.notify_settings().enabled);
        assert!(!app.pending_save);
    }

    #[test]
    fn reselecting_the_current_level_does_not_resend() {
        let mut app = offline_app();
        let brightness = app.state.brightness;
        let speed = app.state.speed;

        app.update(Message::BrightnessChanged(brightness));
        app.update(Message::SpeedChanged(speed));
        assert!(!app.dirty);

        app.update(Message::BrightnessChanged(brightness - 1));
        assert!(app.dirty);
        assert_eq!(app.state.brightness, brightness - 1);

        app.dirty = false;
        app.update(Message::SpeedChanged(MIN_SPEED));
        assert!(app.dirty);
        assert_eq!(app.state.speed, MIN_SPEED);
    }

    #[test]
    fn reselecting_the_current_effect_does_not_resend() {
        let mut app = offline_app();
        let effect = app.state.effect;

        app.update(Message::EffectSelected(effect));

        assert!(!app.dirty);
        assert_eq!(app.state.effect, effect);
    }

    #[test]
    fn reselecting_the_current_effect_keeps_auto_apply_paused() {
        let mut app = offline_app();
        app.auto_apply_paused = true;
        let effect = app.state.effect;

        app.update(Message::EffectSelected(effect));

        assert!(app.auto_apply_paused);
        assert!(!app.dirty);
    }

    #[test]
    fn selecting_a_different_effect_marks_dirty() {
        let mut app = offline_app();
        let other = if app.state.effect == Effect::Static {
            Effect::Breathing
        } else {
            Effect::Static
        };

        app.update(Message::EffectSelected(other));

        assert!(app.dirty);
        assert_eq!(app.state.effect, other);
    }

    #[test]
    fn parse_manual_device_accepts_valid_ids() {
        let device = parse_manual_device("0C45", "8501", "", "").unwrap();
        assert_eq!(
            device,
            DeviceConfig {
                vendor_id: 0x0C45,
                product_id: 0x8501,
                interface_number: None,
                usage_page: None,
            }
        );
    }

    #[test]
    fn parse_manual_device_accepts_hex_prefix_and_optional_fields() {
        let device = parse_manual_device("0x0C45", "0x8501", "1", "0xFF1C").unwrap();
        assert_eq!(device.vendor_id, 0x0C45);
        assert_eq!(device.product_id, 0x8501);
        assert_eq!(device.interface_number, Some(1));
        assert_eq!(device.usage_page, Some(0xFF1C));
    }

    #[test]
    fn parse_manual_device_rejects_invalid_ids() {
        let error = parse_manual_device("ZZZZ", "8501", "", "").unwrap_err();
        assert_eq!(error.title, "Invalid Vendor ID");
        assert_eq!(error.detail, Some("Use hexadecimal, such as 0C45."));

        let error = parse_manual_device("0C45", "ZZZZ", "", "").unwrap_err();
        assert_eq!(error.title, "Invalid Product ID");
        assert_eq!(error.detail, Some("Use hexadecimal, such as 8501."));
    }

    #[test]
    fn parse_manual_device_rejects_zero_ids() {
        let error = parse_manual_device("0000", "8501", "", "").unwrap_err();
        assert_eq!(error.title, "VID and PID must not be zero");
        assert_eq!(error.detail, None);

        let error = parse_manual_device("0C45", "0", "", "").unwrap_err();
        assert_eq!(error.title, "VID and PID must not be zero");
    }

    #[test]
    fn parse_manual_device_rejects_negative_interface() {
        let error = parse_manual_device("0C45", "8501", "-1", "").unwrap_err();
        assert_eq!(error.title, "Invalid interface");
        assert_eq!(
            error.detail,
            Some("Enter a non-negative integer or leave it blank.")
        );
    }

    #[test]
    fn keyboard_layout_is_a_tkl_with_one_iso_enter() {
        let keys = keyboard_layout();
        // 87 ANSI TKL keys, plus the two extra ABNT2 keys.
        assert_eq!(keys.len(), 89);
        assert_eq!(keys.iter().filter(|key| key.iso_enter).count(), 1);
        for key in &keys {
            assert!(key.x >= 0.0 && key.x + key.width <= KEYBOARD_UNITS_WIDE + f32::EPSILON);
            assert!(key.y >= 0.0 && key.y + key.height <= KEYBOARD_UNITS_HIGH + f32::EPSILON);
        }
    }

    #[test]
    fn noise_stays_in_unit_range_and_is_stable() {
        for seed in 0..10_000 {
            let value = noise(seed);
            assert!((0.0..1.0).contains(&value), "seed {seed} gave {value}");
            assert_eq!(value, noise(seed));
        }
    }

    #[test]
    fn speed_pace_increases_with_the_level() {
        let paces: Vec<f32> = (MIN_SPEED..=MAX_SPEED).map(speed_pace).collect();
        assert!(paces.windows(2).all(|pair| pair[0] < pair[1]));
    }

    #[test]
    fn simulated_presses_stay_within_the_fade_window() {
        let keys = keyboard_layout();
        let pace = speed_pace(DEFAULT_SPEED);
        let presses = simulated_presses(&keys, 12.34, pace);
        assert!(!presses.is_empty());
        for press in presses {
            assert!(press.key < keys.len());
            assert!((0.0..BLOOM_FADE).contains(&press.age));
        }
    }

    #[test]
    fn key_light_intensity_stays_in_range_for_every_effect() {
        let keys = keyboard_layout();
        let base = Color::WHITE;
        for effect in Effect::ALL {
            for step in 0..40 {
                let time = step as f32 * 0.37;
                let pace = speed_pace(1 + (step % 5) as u8);
                let presses = simulated_presses(&keys, time, pace);
                for (index, key) in keys.iter().enumerate() {
                    let (_, intensity) = key_light(effect, base, time, pace, &presses, index, key);
                    assert!(
                        (0.0..=1.0).contains(&intensity),
                        "{effect:?} gave {intensity} at {time}s"
                    );
                    match effect {
                        Effect::Static => assert_eq!(intensity, 1.0),
                        Effect::Off => assert_eq!(intensity, 0.0),
                        _ => {}
                    }
                }
            }
        }
    }

    #[test]
    fn only_static_and_off_are_still() {
        for effect in Effect::ALL {
            assert_eq!(
                effect_is_animated(effect),
                !matches!(effect, Effect::Static | Effect::Off)
            );
        }
    }

    #[test]
    fn parse_manual_device_rejects_invalid_usage_page() {
        let error = parse_manual_device("0C45", "8501", "", "XYZ").unwrap_err();
        assert_eq!(error.title, "Invalid usage page");
        assert_eq!(
            error.detail,
            Some("Use hexadecimal, such as FF1C, or leave it blank.")
        );
    }
}
