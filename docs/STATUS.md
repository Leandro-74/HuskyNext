# Status

Living state of the project. Rewritten at the end of each session; not an append-only log.

## Current state

- The interface redesign (issue #15) and the first version of the animated keyboard preview (issue #16) were merged from `gui/redesign-refined` through `beta` into `main` at `830250f` (2026-12-18); the push-triggered CI on `main` (run 50318623187, Linux and Windows, Rust 1.88.0 and stable) passes. `beta` was then moved to `main` for the next cycle and `gui/redesign-refined` was deleted; follow-up work, including the animation corrections, goes directly to `beta`.
  - Redesign: neutral dark theme, a drawn Husky Sled (TKL, ABNT2) preview with a summary, effect grid first, segmented brightness and speed controls, a color column (picker, HEX field, presets) instead of RGB sliders, a collapsible manual device setup, and the udev help shown only on Linux. The minimum window size is 1000 × 640 so labels do not wrap.
  - Behavior did not change: automatic-apply timing, configuration saving, device selection, and notification settings work as before. Clicking the already-selected brightness or speed level no longer resends or saves.
  - The pre-merge review gate ran read-only rounds over the interface state, the preview and animation code, and documentation against code, then two rounds over the fix deltas; the last round found nothing. Confirmed fixes: the redundant resend above, labels wrapping at the minimum window size, and documentation statements about the device's input report, device rescans, and the udev help. Non-blocking findings became issues #17, #18, and #19; two animation defects were recorded on #16.
- The previous cycle merged `beta` into `main` at `a6d52b5` (2026-12-16, CI run 49803299150 passes) after its own review gate; its non-blocking findings are issues #10–#13.
- Issue #14 (state-read feasibility) is complete and closed as tested write-only (2026-12-20, Arch Linux, real keyboard; details in [STATE-READ-RESEARCH.md](STATE-READ-RESEARCH.md)). Software-side probes (2026-12-16) showed feature reads return no data, control input reads stall, and the lighting input reply mirrors the host's last packet (proven with invalid `0xEE` fields; a constant companion Consumer report `03 01 04` correlates with effect-byte changes on writes). The physical-button phase added passive listening around visible Fn+F7–F12 effect changes and physical color/brightness/speed changes — zero reports on the vendor interface in all phases — plus post-change solicitation probes (feature reads, zero packet, `0xEE` packet) identical to the software-side baseline. The saved configuration remains the only known state after physical changes; the saved state was restored with `--notify complete` and the user confirmed the previous Static appearance visually.
- Keyboard alerts for agent harness events are implemented and unreleased (issues #5 and #6). `huskynext --notify KIND [--from HARNESS]` flashes twice quickly for the kind (defaults: green complete, yellow attention, red error), then restores the previous lighting. Alerts only run when the saved effect is Static and change only the color, alternating the current color with the alert color without going dark; other effects ignore the alert. No harness is enabled by default; the Notifications page toggles the master switch, each harness, and each alert color, and warns when the last-saved effect is not Static.
- Enabling keyboard alerts in the GUI is now gated by the last-saved effect (issue #20, unreleased on `beta`): the master switch and harness switches cannot be turned on while the last-saved effect is not Static (rejected with a notice and no IO); turning off is always allowed, and when a successful save changes the last-saved effect away from Static the master switch turns off automatically through the pending save and is not re-enabled on returning to Static (#21; per-harness choices remain inert while the master is off). The Notifications warning reads the same last-saved effect (tracked from the last successful configuration save), closing the divergence in issue #17. Runtime playback is unchanged.
- Harness integrations are managed automatically (issue #8, commit `eda506e`):
  - Enabling a harness on the Notifications page detects its configuration directory or executable, then installs or updates the plugin/hooks using the absolute path to the HuskyNext executable. Configuration locations honor `XDG_CONFIG_HOME`, `CODEX_HOME`, and `CLAUDE_CONFIG_DIR` when set to absolute paths.
  - Disabling a harness removes only HuskyNext-managed entries and preserves unrelated user settings, including empty hook arrays, foreign hook groups, hand-edited managed files, and pre-existing empty files. A pre-existing Codex `notify` value is backed up under `~/.huskynext/integrations/` and restored on removal.
  - The Notifications page shows each harness as Detected or Not found. At startup, detected harnesses that are enabled have missing integrations restored.
  - Installed entries call `huskynext --hook HARNESS EVENT`, which runs alerts quietly and implements the Antigravity/Cursor hook responses without helper scripts.
- `integrations/` templates mirror those `--hook` entries for manual setups.

## Verification

| System | Commit | Checks run | Result |
| --- | --- | --- | --- |
| Linux + Windows (CI, `workflow_dispatch` on `beta`, run 50715735885) | `0dd5a06` | Same four checks on Linux and Windows, Rust 1.88.0 and stable | Pass |
| Linux + Windows (CI, `workflow_dispatch` on `beta`, run 50707447124) | `3f5be9e` | Same four checks on Linux and Windows, Rust 1.88.0 and stable | Pass |
| Linux + Windows (CI, push on `main`, run 50318623187) | `830250f` (merge) | `cargo fmt --all --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test --all-targets`, `cargo build --release` on Linux and Windows, Rust 1.88.0 and stable | Pass |
| Windows (local, `stable-x86_64-pc-windows-msvc`) | `2907d1e` | Same four checks (114 tests: 98 library + 16 binary); `--list` smoke test exits 0 | Pass |
| Windows (local, `stable-x86_64-pc-windows-msvc`) | `2a1d086` | Same four checks (113 tests: 97 library + 16 binary) | Pass |
| Linux + Windows (CI, push on `main`, run 49803299150) | `a6d52b5` (merge) | Same four checks on Linux and Windows, Rust 1.88.0 and stable | Pass |
| Linux + Windows (CI, `workflow_dispatch` on `beta`, run 49802632535) | `6be4dda` | Same four checks on Linux and Windows, Rust 1.88.0 and stable | Pass |
| Windows (local, `stable-x86_64-pc-windows-msvc`) | `6be4dda` | Same four checks (107 tests: 91 library + 16 binary); release build and `--hook`/`--from` smoke tests pass | Pass |
| Windows (local, `stable-x86_64-pc-windows-gnu`) | `3e74705` | Same four checks for the settings core (76 tests on Windows); release build repeated at `9164d5f` | Pass |

Feature-specific verification:

- Redesigned interface and animated preview (issues #15 and #16, Windows): every page was checked from screenshots at the default size and at the 1000 × 640 minimum; the lighting controls were not clicked on that machine because its saved device is not a Husky keyboard; the effect animations were checked from captured frames at the default speed only. Label widths for Noto Sans and DejaVu Sans were checked by calculation, not on a Linux desktop. The new interface has not been seen on Linux or on the real keyboard.
- A unit test builds the application without disk, HID, or harness access and checks that reselecting the current brightness or speed level does not mark the state for sending.
- Preview unit tests cover the keyboard layout (89 keys, one ISO Enter, all keys inside the board), the noise function range, speed pacing, simulated key presses, and per-effect intensity bounds (Static always lit, Off always dark).
- Integration unit tests use temporary homes and cover harness detection, OpenCode plugin conflict handling and legacy removal, idempotent Claude/Antigravity/Cursor hook merging and cleanup, Codex `notify` backup/restore (including corrupt, non-UTF8, and unreadable backups), preservation of unrelated configuration (empty hook arrays, foreign groups, symlinks and symlink chains, hand-edited managed plugins), invalid JSON handling, and `is_integrated` tracking.
- `--hook` argument parsing and Antigravity payload mapping are unit-tested. A Windows CLI smoke test confirmed `--hook antigravity stop` prints `{"decision":"stop"}`, `--hook cursor complete` prints `{}`, Claude Code/Codex hook invocations exit 0 silently (alerts gated off in the current config), a malformed leading `--hook` invocation also exits 0 silently, and `--from`/`--from=` precedence is first-token-wins.
- Alert pattern tests cover the Static-only gate, preservation of effect/brightness/speed, the four-step alert/base/alert/base sequence with no dark step, and flash timing pinned to literal 150 ms on / 100 ms gap (lengthened from 80/60 at the user's request on the real keyboard, issue #22; the user confirmed the new timing looks right on the real keyboard on 2026-12-20). A byte-level report-conformance test asserts that every alert step report differs from the base report only at the protocol's variable offsets, preserves the speed byte, and ends with the base report restored byte for byte.
- Alert activation gate tests (issues #20/#17, Linux unit tests): rejected master/harness turn-on through `update` leaves settings unchanged with a notice and no IO; gate decisions for allowed turn-on/turn-off and tracking from the last successful save are covered via the gate/record helpers (accepted toggles through `update` would write the real configuration file in tests; the hash of `~/.huskynext/config.json` was verified unchanged across the test run); auto-off transitions on leaving Static (#21) are covered IO-free through `record_saved_effect`, including pending-save scheduling, earlier-deadline preservation, and no re-enable on returning to Static.
- User-reported hardware/GUI session (2026-12-16, previous interface): on the real keyboard, the Notifications page showed Detected state, enabling a harness installed its integration, disabling removed it, and the alert pattern plus restore worked on the device. Recorded as user-reported, not CI evidence.
- State-read probe session (2026-12-16, Arch Linux, real keyboard, issue #14): interface inventory, feature tests, and passive hidraw listening around software sends; details in [STATE-READ-RESEARCH.md](STATE-READ-RESEARCH.md).
- Physical-button and post-change solicitation session (2026-12-20, Arch Linux, real keyboard, issue #14): passive listening around Fn+F7 ×4, Fn+F7–F12, and physical color/brightness/speed sequences produced zero vendor-interface (`hidraw1`) reports (22/198/326 boot-interface reports decoded as ordinary typing/shortcuts); feature reads (`EPIPE` on `hidraw1`, 0 bytes on `hidraw0`), zero-packet replies, and the `0xEE` mirror reply were identical to the 2026-12-16 baseline with the physical state altered; saved state restored via `--notify complete` (exit 0) and user-confirmed visually. Details in [STATE-READ-RESEARCH.md](STATE-READ-RESEARCH.md).

## Work in progress

- Issue #16 (animated keyboard preview): open. The preview animates every effect except Static and Off at about 30 frames per second, only while the Lighting page is shown and brightness is above 0; it follows the selected speed and brightness, and reactive effects simulate typing. The animations are approximations made from the effect names and some differ from the real keyboard; they await the user's recorded per-effect specification. Two known defects are recorded on the issue: the hourly clock wrap makes some animations jump, and Line Reactive never reaches the ISO Enter.

## Next steps

- Correct the effect animations from the user's recorded per-effect specification (issue #16), directly on `beta`.
- Live verification with a real harness turn (Claude Code, Codex, or Cursor event delivered end to end to the keyboard).
- Follow-up issues #10–#13, #18 (pause the preview while minimized), and #19 (reselecting the current effect resends).

## Blockers and gaps

- The preview animations are approximations and are not verified against the real keyboard (issue #16).
- The redesigned interface is unverified on Linux and has not been seen on the real keyboard.
- Physical-button changes cannot be detected: they emit no vendor-interface reports and no tested read path exposes the device state (#14, tested write-only), so the saved configuration remains the only known state and may silently diverge from the real device.
- Claude Code, Codex, and Cursor integrations remain unverified with the real applications delivering a live turn; OpenCode and Antigravity were verified with stubs and sandboxed file operations, not live event delivery.
- An executable path containing a backtick (Unix) is not recognized as integrated in a hand-edited OpenCode plugin; detection-only edge case.
- Arch Linux remains covered only as generic Linux through Ubuntu CI for automated checks; the Arch hardware reports are user-reported, not CI evidence.
