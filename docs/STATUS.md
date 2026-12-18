# Status

Living state of the project. Rewritten at the end of each session; not an append-only log.

## Current state

- The interface redesign (issue #15, commit `a233246`; ISO Enter drawn as one L-shaped key, commit `383c126`) and the first version of the animated keyboard preview (issue #16, commit `2a1d086`) are on `gui/redesign-refined`. They passed the local Windows checks recorded in Verification below and are being merged through `beta` into `main`; no merge or CI run for these commits has happened yet. Behavior did not change: automatic-apply timing, configuration saving, device selection, and notification settings work as before. `beta` was merged into `main` at `a6d52b5` (2026-12-16); the push-triggered CI on `main` (run 49803299150, Linux and Windows, Rust 1.88.0 and stable) passes. A fresh `beta` was then recreated from `main` at `10b536d` for the next cycle. Issue #14 software-side probes ran on 2026-12-16 (Arch Linux, real keyboard) and are recorded in [STATE-READ-RESEARCH.md](STATE-READ-RESEARCH.md): feature reads return no data, control input reads stall, and the lighting input reply mirrors the host's last packet (proven with invalid `0xEE` fields), so none of those can reveal physical-button changes; a constant companion Consumer report (`03 01 04`) correlates with effect-byte changes. The physical-button listening phase is pending the user at the keyboard. The pre-merge review gate completed before the previous merge: multi-round read-only reviews over the whole `main...beta` diff plus focused rounds over each fix delta found and fixed confirmed bugs (alert restore on write errors, silent startup install failures, config rollback consistency, integration preservation of unrelated settings, symlink handling, and config-directory environment variables). No confirmed blockers remained; non-blocking findings became follow-up issues #10–#13.
- Keyboard alerts for agent harness events are implemented and unreleased (issues #5 and #6). `huskynext --notify KIND [--from HARNESS]` flashes twice quickly for the kind (defaults: green complete, yellow attention, red error), then restores the previous lighting. Alerts only run when the saved effect is Static and change only the color, alternating the current color with the alert color without going dark; other effects ignore the alert. No harness is enabled by default; the Notifications page toggles the master switch, each harness, and each alert color, and notes the Static-only rule.
- Harness integrations are managed automatically (issue #8, commit `eda506e`):
  - Enabling a harness on the Notifications page detects its configuration directory or executable, then installs or updates the plugin/hooks using the absolute path to the HuskyNext executable. Configuration locations honor `XDG_CONFIG_HOME`, `CODEX_HOME`, and `CLAUDE_CONFIG_DIR` when set to absolute paths.
  - Disabling a harness removes only HuskyNext-managed entries and preserves unrelated user settings, including empty hook arrays, foreign hook groups, hand-edited managed files, and pre-existing empty files. A pre-existing Codex `notify` value is backed up under `~/.huskynext/integrations/` and restored on removal.
  - The Notifications page shows each harness as Detected or Not found. At startup, detected harnesses that are enabled have missing integrations restored.
  - Installed entries call `huskynext --hook HARNESS EVENT`, which runs alerts quietly and implements the Antigravity/Cursor hook responses without helper scripts.
- `integrations/` templates now mirror those `--hook` entries for manual setups.

## Verification

| System | Commit | Checks run | Result |
| --- | --- | --- | --- |
| Linux (Ubuntu CI) | `69668a1` (base) | `cargo fmt --all --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test --all-targets`, `cargo build --release`, Rust 1.88.0 and stable | Pass |
| Linux + Windows (CI, `workflow_dispatch` on `beta`, run 49791038497) | `8ae4e16` | Same four checks on Linux and Windows, Rust 1.88.0 and stable | Pass |
| Linux + Windows (CI, `workflow_dispatch` on `beta`, run 49801771295) | `1c59fec` | Same four checks on Linux and Windows, Rust 1.88.0 and stable | Pass |
| Linux + Windows (CI, `workflow_dispatch` on `beta`, run 49802632535) | `6be4dda` | Same four checks on Linux and Windows, Rust 1.88.0 and stable | Pass |
| Linux + Windows (CI, push on `main`, run 49803299150) | `a6d52b5` (merge) | Same four checks on Linux and Windows, Rust 1.88.0 and stable | Pass |
| Windows (local, `stable-x86_64-pc-windows-gnu`) | `3e74705` | Same four checks for the settings core (76 tests on Windows); release build repeated at `9164d5f` | Pass |
| Windows (local, `stable-x86_64-pc-windows-msvc`) | `8482595` | Same four checks (77 tests); `--list` smoke test runs (no Husky device attached on that machine) | Pass |
| Windows (local, `stable-x86_64-pc-windows-msvc`) | `082d608` | Same four checks; 96 tests (80 library + 16 binary); release build succeeded | Pass |
| Windows (local, `stable-x86_64-pc-windows-msvc`) | `d2c0454` (merge) | Same four checks (97 tests: 81 library + 16 binary); `--list` smoke test runs | Pass |
| Windows (local, `stable-x86_64-pc-windows-msvc`) | `6be4dda` | Same four checks (107 tests: 91 library + 16 binary); release build and `--hook`/`--from` smoke tests pass | Pass |
| Windows (local, `stable-x86_64-pc-windows-msvc`) | `2a1d086` | `cargo fmt --all --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test --all-targets` (113 tests: 97 library + 16 binary), `cargo build --release` | Pass |

Feature-specific verification:

- Integration unit tests use temporary homes and cover harness detection, OpenCode plugin conflict handling and legacy removal, idempotent Claude/Antigravity/Cursor hook merging and cleanup, Codex `notify` backup/restore (including corrupt, non-UTF8, and unreadable backups), preservation of unrelated configuration (empty hook arrays, foreign groups, symlinks and symlink chains, hand-edited managed plugins), invalid JSON handling, and `is_integrated` tracking.
- `--hook` argument parsing and Antigravity payload mapping are unit-tested. A Windows CLI smoke test confirmed `--hook antigravity stop` prints `{"decision":"stop"}`, `--hook cursor complete` prints `{}`, Claude Code/Codex hook invocations exit 0 silently (alerts gated off in the current config), a malformed leading `--hook` invocation also exits 0 silently, and `--from`/`--from=` precedence is first-token-wins.
- Alert pattern tests cover the Static-only gate, preservation of effect/brightness/speed, the four-step alert/base/alert/base sequence with no dark step, and flash timing pinned to literal 80 ms on / 60 ms gap.
- A byte-level report-conformance test asserts that every alert step report differs from the base report only at the protocol's variable offsets, preserves the speed byte, and ends with the base report restored byte for byte. It was adapted to the Static-only pattern when the two branches were merged; an earlier offline capture of 45 reports validated the superseded pattern.
- User-reported hardware/GUI session (2026-12-16): on the real keyboard, the Notifications page showed Detected state, enabling a harness installed its integration, disabling removed it, and the alert pattern plus restore worked on the device. Earlier user-reported Arch run (2026-12-14): `huskynext --notify` worked on the real keyboard with then-uncommitted changes that later landed as `082d608`. Both are recorded as user-reported, not CI evidence.
- State-read probe session (2026-12-16, Arch Linux, real keyboard, issue #14): full interface inventory (the 194-byte interface-1 descriptor declares Input+Output for vendor Report ID `0x04`; the only feature report is 64 bytes on interface 0), feature tests (interface 1 `GET_FEATURE` stalls with `EPIPE`; interface 0 ACKs `SET_FEATURE` but `GET_FEATURE` always returns 0 bytes), passive hidraw listening around software sends (input Report ID `0x04` arrives about 1 ms after each output and mirrors it byte-for-byte — proven with `0xEE` fields — while `GET_INPUT` stalls with `EPIPE`; a constant companion Consumer report `03 01 04` correlates with effect-byte changes), and a release build plus `huskynext --list` smoke run. Physical-button phase pending; details in [STATE-READ-RESEARCH.md](STATE-READ-RESEARCH.md).
- Redesigned interface and animated preview (issues #15 and #16, Windows, commit `2a1d086`): each page was checked visually from screenshots on Windows; the lighting controls were not clicked on that machine because its saved device is not a Husky keyboard; the effect animations were checked from captured frames at the default speed only; the new interface has not been seen on Linux or on the real keyboard.
- Pre-merge review: read-only review rounds over the full diff and each fix delta, with every finding triaged against the code and the full test battery running in parallel. Non-blocking findings became follow-up issues #10 (UI-thread IO and detection freshness), #11 (Windows shell quoting metacharacters), #12 (pre-existing empty config files), and #13 (test coverage for alert playback and integration edge cases).

## Work in progress

- Issue #16 (animated keyboard preview): open. The preview animates every animated effect (everything except Static and Off) at about 30 frames per second, only while the Lighting page is shown and brightness is above 0; it follows the selected speed and brightness, and reactive effects (Reactive, Line Reactive, Blooming, Single Off) simulate typing. The animations are approximations made from the effect names; the firmware's exact patterns are not documented. They await the user's recorded per-effect specification, after which the animations will be corrected.
- Issue #14 (state-read feasibility research): software-side probes complete and recorded in `docs/STATE-READ-RESEARCH.md` (feature reads return no data; the solicited input reply mirrors the host packet). Remaining: passive listening during physical-button presses plus post-change solicitation probes, pending the user at the keyboard; then close as tested write-only or open the follow-up design issue if readable state exists.

## Next steps

- Correct the effect animations from the user's recorded per-effect specification (issue #16).
- Physical-button phase for issue #14 following `docs/STATE-READ-RESEARCH.md` (interface inventory, feature probes, and software-change listening are done): passively listen while changing state via the physical buttons, then run the post-change solicitation probes before restoring the saved state. Only if readable state exists, open the follow-up design issue (`--read` diagnostic and on-demand GUI sync); otherwise record the tested write-only conclusion in `docs/PROTOCOL.md` and close #14.
- Live verification with a real harness turn (Claude Code, Codex, or Cursor event delivered end to end to the keyboard); integrations are currently verified by unit tests, stubs, and the GUI toggle session.
- Follow-up issues #10–#13.

## Blockers and gaps

- Whether physical-button changes emit spontaneous reports encoding the lighting state is unknown until the issue #14 physical phase; feature reads, control input reads, and the solicited input echo are tested negatives (the echo mirrors the host packet), so until then the saved configuration remains the only known state (see `docs/STATE-READ-RESEARCH.md`).
- Claude Code, Codex, and Cursor integrations remain unverified with the real applications delivering a live turn; OpenCode and Antigravity were verified with stubs and sandboxed file operations, not live event delivery.
- An executable path containing a backtick (Unix) is not recognized as integrated in a hand-edited OpenCode plugin; detection-only edge case.
- Arch Linux remains covered only as generic Linux through Ubuntu CI for automated checks; the Arch hardware reports above are user-reported, not CI evidence.
- The preview animations are approximations made from the effect names and are not verified against the real keyboard (issue #16).
- The redesigned interface is unverified on Linux and has not been seen on the real keyboard.
