# Status

Living state of the project. Rewritten at the end of each session; not an append-only log.

## Current state

- Branch `beta` (from `main` at `69668a1`): keyboard alerts for agent harness events are implemented and unreleased (issues #5 and #6).
- `huskynext --notify KIND [--from HARNESS]` flashes twice quickly for the kind (defaults: green complete, yellow attention, red error), then restores the previous lighting. Alerts only run when the saved effect is Static and change only the color, alternating the current color with the alert color without going dark; other effects ignore the alert. No harness is enabled by default; the Notifications page toggles the master switch, each harness, and each alert color, and notes the Static-only rule.
- Harness integrations are managed automatically (issue #8, commit `eda506e`):
  - Enabling a harness on the Notifications page detects its configuration directory or executable, then installs or updates the plugin/hooks using the absolute path to the HuskyNext executable.
  - Disabling a harness removes only HuskyNext-managed entries and preserves unrelated user settings. A pre-existing Codex `notify` value is backed up under `~/.huskynext/integrations/` and restored on removal.
  - The Notifications page shows each harness as Detected or Not found. At startup, detected harnesses that are enabled have missing integrations restored.
  - Installed entries call `huskynext --hook HARNESS EVENT`, which runs alerts quietly and implements the Antigravity/Cursor hook responses without helper scripts.
- `integrations/` templates now mirror those `--hook` entries for manual setups.

## Verification

| System | Commit | Checks run | Result |
| --- | --- | --- | --- |
| Linux (Ubuntu CI) | `69668a1` (base) | `cargo fmt --all --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test --all-targets`, `cargo build --release`, Rust 1.88.0 and stable | Pass |
| Windows (local, `stable-x86_64-pc-windows-msvc`) | `082d608` | Same four checks; 96 tests (80 library + 16 binary); release build succeeded | Pass |

Feature-specific verification:

- Integration unit tests use temporary homes and cover harness detection, OpenCode plugin conflict handling and legacy removal, idempotent Claude/Antigravity/Cursor hook merging and cleanup, Codex `notify` backup/restore, preservation of unrelated configuration, invalid JSON handling, and `is_integrated` tracking.
- `--hook` argument parsing and Antigravity payload mapping are unit-tested. A Windows CLI smoke test confirmed `--hook antigravity stop` prints `{"decision":"stop"}`, `--hook cursor complete` prints `{}`, and Claude Code/Codex hook invocations exit 0 silently (alerts gated off in the current config).
- Alert pattern tests cover the Static-only gate, preservation of effect/brightness/speed, the four-step base/alert/base/alert/base sequence with no dark step, and flash timing of 80 ms on / 60 ms gap.
- The Notifications page was not exercised interactively on a desktop session, and no live harness configuration was modified during verification (all file operations were sandboxed in tests).

## Work in progress

- None.

## Next steps

- Push `beta` so CI verifies the latest commits (`eda506e`, `082d608`) on Linux and with Rust 1.88.0.
- Desktop/hardware session: open the Notifications page, confirm OpenCode/Claude Code show as Detected, toggle one on and verify the generated integration, toggle it off and verify removal, then confirm the real keyboard alert and restore with a saved device.
- Decide when `beta` is ready to merge or open a pull request into `main`.

## Blockers and gaps

- Live GUI toggle of a real harness and the resulting file changes/removal have not been exercised outside unit tests.
- Real-keyboard behavior of the faster two-flash color-only pattern remains unverified; confirm the timing feels right on hardware.
- Claude Code, Codex, and Cursor integrations remain unverified with the real applications; OpenCode and Antigravity were verified with stubs, not live event delivery to hardware.
- Linux and Rust 1.88 verification for `eda506e` and `082d608` is pending CI; local evidence is Windows stable only. Arch Linux remains covered only as generic Linux through Ubuntu CI.
