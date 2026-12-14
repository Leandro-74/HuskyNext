# Status

Living state of the project. Rewritten at the end of each session; not an append-only log.

## Current state

- Branch `beta` (from `main` at `69668a1`): keyboard alerts for agent harness events are implemented and unreleased (issues #5 and #6).
- `huskynext --notify KIND [--from HARNESS]` flashes twice quickly in the configured color for the kind (defaults: green complete, yellow attention, red error), then restores the previous lighting. No harness is enabled by default; the Notifications page toggles the master switch, each harness, and each alert color.
- Documented integrations in `integrations/` pass `--from <harness>` for OpenCode, Antigravity, Claude Code, Codex, and Cursor.

## Verification

| System | Commit | Checks run | Result |
| --- | --- | --- | --- |
| Linux (Ubuntu CI) | `69668a1` (base) | `cargo fmt --all --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test --all-targets`, `cargo build --release`, Rust 1.88.0 and stable | Pass |
| Windows (local, `stable-x86_64-pc-windows-gnu`) | `3e74705` | Same four checks for the settings core (76 tests on Windows); release build repeated at `9164d5f` | Pass |

Feature-specific verification:

- GUI Notifications page compiles and passes clippy/tests; it is not yet exercised interactively on a desktop session.
- Antigravity and Cursor scripts were re-run with stubbed payloads and a stub `huskynext` after adding `--from`: logs show `--notify error --from antigravity`, `--notify complete --from antigravity`, `--notify attention --from antigravity`, and `--notify error --from cursor`, with the expected JSON responses.
- OpenCode plugin syntax re-checked after adding `--from opencode`; Claude Code hooks JSON validated only (upstream-docs based, not run live).
- CLI smoke test on Windows: `--notify complete --from opencode` exits 0 with an ignored message while OpenCode is disabled by default. A no-source manual attempt reached the HID write with the default candidate (no saved device on this machine) and failed with a WriteFile error; see blockers.

## Work in progress

- None. This rewrite closes the session for issue #6 on branch `beta`.

## Next steps

- Hardware session (user, a few hours after the beta settings work): save the keyboard on the Connection page, enable a harness on the Notifications page, and run `huskynext --notify complete --from opencode` plus one harness turn end to confirm pattern, timing, and restore on the real device.
- Decide when `beta` is ready to merge or open a pull request into `main`.

## Blockers and gaps

- Real-keyboard behavior of the two-flash patterns is unverified; the manual Windows smoke above failed at the HID write using the default candidate without a saved device, so the hardware session should confirm whether saved-device selection resolves it.
- Claude Code, Codex, and Cursor integrations remain unverified live (upstream documentation based); Antigravity and OpenCode were verified with stub binaries, not with the real application writing to hardware.
- Local Windows MSVC toolchain remains unverified on the development machine (no local linker); GNU local runs and Windows CI are the evidence. Arch Linux remains covered only as generic Linux through Ubuntu CI.
