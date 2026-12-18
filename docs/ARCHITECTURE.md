# Architecture

HuskyNext is a Rust desktop application that controls the Husky Sled keyboard lighting over USB HID. The full protocol is described in [PROTOCOL.md](PROTOCOL.md); this file is only the code map.

## Entry points

- `src/main.rs` — command-line diagnostics (`--help`, `--version`, `--list`, `--hook`, `--notify`, `--test`, in that priority order) and GUI startup.
- `src/app.rs` — iced application entry (`run()`), window settings, application state, and automatic apply.

## Modules

| Module | Responsibility |
| --- | --- |
| `src/lib.rs` | Library root re-exporting the modules below. |
| `src/app.rs` | Iced interface, application state, device list, automatic send timer, debounced configuration saving, and the animated keyboard preview (effect animations approximated from the effect names). |
| `src/color.rs` | HSV/RGB conversion and HEX parsing/formatting. |
| `src/config.rs` | Reading and writing `~/.huskynext/config.json`, legacy flat-format compatibility, sanitization on load, and atomic writes. |
| `src/device.rs` | HID enumeration, candidate discovery and selection, stale-path rediscovery, report validation, and writes through `hidapi`. |
| `src/integrations.rs` | Harness detection and idempotent installation and removal of plugin/hook configuration. The startup reconciliation loop that reinstalls missing integrations for enabled harnesses lives in `src/app.rs`. |
| `src/protocol.rs` | Report layout, effects, brightness and speed levels, color encoding, and lighting-state sanitization. |
| `src/main.rs` | Argument parsing, diagnostics output, `--notify`/`--hook` alert dispatch, and GUI launch. |
| `src/notify.rs` | Alert kinds (`complete`, `attention`, `error`) and the fast, Static-only color pulses played by `--notify` and `--hook`, always ending by restoring the previous state. |

## Invariants

- Every HID output report carries the complete lighting state (effect, brightness, speed, and RGB) in 64 bytes; the application only writes, and the input report the keyboard sends back mirrors the packet without carrying state. See `docs/PROTOCOL.md`.
- Invalid saved values are sanitized before any send: unknown effects become Static, brightness is clamped to 0–100%, and speed to levels 1–5.
- When a device is saved, `--test`, `--notify`/`--hook` alerts, and normal sends only use that device; if it is missing, the send fails instead of targeting another device.
- The configuration is written atomically. The lighting state is only saved after a successful send; notification settings are saved immediately when changed.
- Permission errors surface a udev hint on Linux and never trigger the stale-path rediscovery cycle.
- Harness integrations only touch HuskyNext-managed entries: uninstalling removes its plugin or hook entries and restores a backed-up Codex `notify` value, leaving unrelated user configuration intact.

## Cross-cutting concerns

- Platform-specific code stays behind `cfg` gates: Linux sysfs descriptor reading and the Linux `application_id` (`src/device.rs`, `src/app.rs`), Unix-only `0600` config permissions, and the Windows rename fallback for atomic saves (`src/config.rs`).
- Linux device access depends on the udev rule in `packaging/99-huskynext.rules`; installation assets live in `packaging/` and `assets/`.
- The Notifications page installs integrations under each harness's own configuration directory (`~/.config/opencode`, `~/.gemini`, `~/.claude`, `~/.codex`, `~/.cursor`) and removes them when the harness is disabled. Installed commands call `huskynext --hook ...` using the absolute executable path; templates in `integrations/` mirror those entries for manual setups.
- Verification state per targeted system (Linux and Windows) is recorded in [STATUS.md](STATUS.md), not here.
