# Status

Living state of the project. Rewritten at the end of each session; not an append-only log.

## Current state

- `beta` was merged into `main` at `a6d52b5` (2026-12-16); the push-triggered CI on `main` (run 49803299150, Linux and Windows, Rust 1.88.0 and stable) passes. A fresh `beta` was then recreated from `main` at `10b536d` for the next cycle: feasibility research (#14) into whether the keyboard lighting state can be read back, registered in [STATE-READ-RESEARCH.md](STATE-READ-RESEARCH.md). No code has changed yet in this cycle. Keyboard alerts for agent harness events are implemented and unreleased (issues #5 and #6). The pre-merge review gate completed before the merge: multi-round read-only reviews over the whole `main...beta` diff plus focused rounds over each fix delta found and fixed confirmed bugs (alert restore on write errors, silent startup install failures, config rollback consistency, integration preservation of unrelated settings, symlink handling, and config-directory environment variables). No confirmed blockers remained; non-blocking findings became follow-up issues #10–#13.
- `huskynext --notify KIND [--from HARNESS]` flashes twice quickly for the kind (defaults: green complete, yellow attention, red error), then restores the previous lighting. Alerts only run when the saved effect is Static and change only the color, alternating the current color with the alert color without going dark; other effects ignore the alert. No harness is enabled by default; the Notifications page toggles the master switch, each harness, and each alert color, and notes the Static-only rule.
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

Feature-specific verification:

- Integration unit tests use temporary homes and cover harness detection, OpenCode plugin conflict handling and legacy removal, idempotent Claude/Antigravity/Cursor hook merging and cleanup, Codex `notify` backup/restore (including corrupt, non-UTF8, and unreadable backups), preservation of unrelated configuration (empty hook arrays, foreign groups, symlinks and symlink chains, hand-edited managed plugins), invalid JSON handling, and `is_integrated` tracking.
- `--hook` argument parsing and Antigravity payload mapping are unit-tested. A Windows CLI smoke test confirmed `--hook antigravity stop` prints `{"decision":"stop"}`, `--hook cursor complete` prints `{}`, Claude Code/Codex hook invocations exit 0 silently (alerts gated off in the current config), a malformed leading `--hook` invocation also exits 0 silently, and `--from`/`--from=` precedence is first-token-wins.
- Alert pattern tests cover the Static-only gate, preservation of effect/brightness/speed, the four-step alert/base/alert/base sequence with no dark step, and flash timing pinned to literal 80 ms on / 60 ms gap.
- A byte-level report-conformance test asserts that every alert step report differs from the base report only at the protocol's variable offsets, preserves the speed byte, and ends with the base report restored byte for byte. It was adapted to the Static-only pattern when the two branches were merged; an earlier offline capture of 45 reports validated the superseded pattern.
- User-reported hardware/GUI session (2026-12-16): on the real keyboard, the Notifications page showed Detected state, enabling a harness installed its integration, disabling removed it, and the alert pattern plus restore worked on the device. Earlier user-reported Arch run (2026-12-14): `huskynext --notify` worked on the real keyboard with then-uncommitted changes that later landed as `082d608`. Both are recorded as user-reported, not CI evidence.
- Pre-merge review: read-only DeepSeek review rounds over the full diff and each fix delta, with the primary agent triaging every finding against the code and the full test battery running in parallel. GUI fixes were delegated and re-verified. Non-blocking findings became follow-up issues #10 (UI-thread IO and detection freshness), #11 (Windows shell quoting metacharacters), #12 (pre-existing empty config files), and #13 (test coverage for alert playback and integration edge cases).

## Work in progress

- Issue #14 (state-read feasibility research): investigation protocol registered in `docs/STATE-READ-RESEARCH.md`. The hardware session is pending — the keyboard is attached to the user's other notebook, where the investigation will continue.

## Next steps

- Hardware session for issue #14 following `docs/STATE-READ-RESEARCH.md`: inventory all interfaces, passively listen while changing state physically and via software, probe feature reports, and record the results. Only if readable state exists, open the follow-up design issue (`--read` diagnostic and on-demand GUI sync).
- Live verification with a real harness turn (Claude Code, Codex, or Cursor event delivered end to end to the keyboard); integrations are currently verified by unit tests, stubs, and the GUI toggle session.
- Follow-up issues #10–#13.

## Blockers and gaps

- Whether the current lighting state can be read from the keyboard is unknown until the issue #14 hardware session; until then the saved configuration remains the only known state (see `docs/STATE-READ-RESEARCH.md`).
- Claude Code, Codex, and Cursor integrations remain unverified with the real applications delivering a live turn; OpenCode and Antigravity were verified with stubs and sandboxed file operations, not live event delivery.
- An executable path containing a backtick (Unix) is not recognized as integrated in a hand-edited OpenCode plugin; detection-only edge case.
- Arch Linux remains covered only as generic Linux through Ubuntu CI for automated checks; the Arch hardware reports above are user-reported, not CI evidence.
