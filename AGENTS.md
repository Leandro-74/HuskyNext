# HuskyNext project instructions

Project-specific facts only. Documentation map: [docs/INDEX.md](docs/INDEX.md).

## Stack

- Rust 1.88 or newer, edition 2024 (`Cargo.toml`).
- GUI: iced 0.14. HID: hidapi 2.6. Config: serde/serde_json in a flat JSON file.
- Linux end-user path: Wayland or X11, `hidraw` backend, libudev development headers at build time, and the udev rule in `packaging/99-huskynext.rules`.

## Targeted systems

- Linux — desktop application target (Wayland/X11). CI-verified on Ubuntu.
- Windows — build, lint, and test target. A working Rust linker is required (MSVC Build Tools for the MSVC toolchain, or the GNU toolchain). Hardware lighting control on Windows is not covered by automated checks.
- Verification state per system lives in `docs/STATUS.md`; do not duplicate results here.

## Issue tracking

- This repository is issue-tracked: it is public and released, not a personal backup. Open an issue before changes and reference it from commits.

## Commands

Linux:

```bash
cargo fmt --all --check
cargo clippy --all-targets -- -D warnings
cargo test --all-targets
cargo build --release
./target/release/huskynext --list
```

Windows (PowerShell):

```powershell
cargo fmt --all --check
cargo clippy --all-targets -- -D warnings
cargo test --all-targets
cargo build --release
.\target\release\huskynext.exe --list
```

## Project rules

- The HID protocol reference is `docs/PROTOCOL.md`; keep code and protocol documentation in agreement in the same commit.
- Platform-specific code stays behind `cfg` gates (Linux sysfs descriptors and `application_id`, Unix `0600` config permissions, Windows atomic-rename fallback). Never narrow one system's path to make the other system pass.
- Every report carries the complete lighting state; validate report length and Report ID before opening the device.
- A saved device is authoritative: sends and `--test` fail instead of falling back to a different device when the saved one is missing.
- Configuration defaults are `~/.huskynext/config.json` (via the home directory on every system); invalid saved values are sanitized before sending.
