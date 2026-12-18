# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project follows [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- Animated keyboard preview on the Lighting page: every animated effect is approximated from its name and follows the selected speed and brightness, reactive effects simulate typing, and the animation only runs while the Lighting page shows an animated effect with brightness above 0.
- Project instructions (`AGENTS.md`) and a `docs/` documentation structure (`INDEX.md`, `ARCHITECTURE.md`, `STATUS.md`), with the protocol reference moved to `docs/PROTOCOL.md`.
- Windows CI verification job running the same format, clippy, test, and release build checks as Linux.
- Windows build-from-source documentation in both READMEs.
- Keyboard alerts with `huskynext --notify complete|attention|error`, restoring the previous lighting after the pattern.
- Notifications page with a master switch for all alerts (no harness is enabled by default; disabled alerts are silently ignored), per-harness toggles, and a color choice for each alert kind.
- Automatic harness integration management: enabling a harness detects it and installs or updates its plugin/hooks, disabling removes the managed integration, and startup restores missing integrations for enabled harnesses.
- `--hook HARNESS EVENT` internal CLI handler used by installed harness integrations to run alerts and answer hook payloads.
- Documented notification integrations for OpenCode, Antigravity, Claude Code, and Cursor in `integrations/` (Codex uses the `notify` entry in `~/.codex/config.toml`; see the README).

### Changed

- Redesigned interface: a neutral dark theme without colored chrome, segmented controls for the five brightness and speed levels, effect selection ahead of the other controls, a keyboard preview that reflects the current color and brightness, quieter notices, a collapsible manual device setup, and the udev permission help shown only on Linux. The RGB channel sliders were removed in favor of the picker, the HEX field, and the presets. The minimum window width grew from 900 to 1000 px so the effect labels and the preview summary fit without wrapping.
- Harness integration examples call `huskynext --hook ...` directly, matching the entries installed by the application.
- Codex `notify` changes preserve and restore an existing user value when the harness is disabled.

### Fixed

- Keyboard alerts now run only while the lighting effect is Static, change only the color (keeping effect, brightness, and speed), alternate the alert color with the current color instead of going dark between flashes, and use much faster flash timings.
- Clippy on Windows: cfg-gated Linux mutations no longer trigger unused-mut warnings outside Linux, keeping Linux behavior unchanged.

## [0.1.0] - 2026-11-23

First public release.

### Added

- Native desktop interface built with iced.
- Color controls with a saturation/value square, hue bar, HEX input, RGB channels and presets.
- Five brightness levels, five speed levels and all 19 lighting effects.
- Automatic application of changes at up to about 8 sends per second, with the color picker sending on mouse release.
- Delayed configuration saving, manual apply and restore defaults.
- HID device discovery with vendor-specific Usage Page detection and a sysfs report descriptor fallback.
- Device list with test, use and forget actions, plus manual entry of vendor ID, product ID, interface and Usage Page.
- Command line diagnostics with `--list`, `--test`, `--version` and `--help`.
- udev rule, desktop entry and icon installation instructions.
- Configuration file at `~/.huskynext/config.json`, written atomically with owner-only permissions.
- Continuous integration workflow for formatting, linting, tests and release build.
- English and Brazilian Portuguese documentation, protocol reference and changelog.

### Changed

- Device discovery results are cached and reused between sends.
- A stale device path triggers one rediscovery and a new send attempt.
- Empty configuration fields are omitted when saving.
- After forgetting a device, the lighting state is preserved and the next device overwrites the previous link fields.
- The recommended udev rule uses `TAG+="uaccess"` instead of making the device writable by every user.

### Fixed

- `--test` fails when the saved device is missing instead of sending the color to a different device.
- Device reports are validated before the device is opened, including the report length and the Report ID.
- Invalid configuration values are sanitized before any send.
- Permission errors are reported with a udev hint and do not cause repeated rediscovery.

### Notes

- Linux only, with Wayland or X11.
- Distributed as source; build with Rust 1.88 or newer.
- The protocol was obtained through reverse engineering and may vary between models and firmware revisions.
