# Status

Living state of the project. Rewritten at the end of each session; not an append-only log.

## Current state

- Branch `beta` (from `main` at `69668a1`): keyboard alerts for agent harness events are implemented and unreleased (issues #5 and #6).
- `huskynext --notify KIND [--from HARNESS]` flashes twice quickly in the configured color for the kind (defaults: green complete, yellow attention, red error), then restores the previous lighting. No harness is enabled by default; the Notifications page toggles the master switch, each harness, and each alert color.
- Documented integrations in `integrations/` pass `--from <harness>` for OpenCode, Antigravity, Claude Code, Codex, and Cursor.
- User-reported hardware test (2026-12-14, Arch Linux notebook): `huskynext --notify` worked on the real keyboard. That machine also holds uncommitted local changes from the same day; they are not in this checkout and are not bound to any commit here, so the report is recorded as user-reported for the basic `--notify` path, not as verification of a specific commit.
- Offline report capture at HEAD: a temporary example dumped every report the committed pattern would send (3 base states × 3 kinds × 5 steps = 45 reports) and a validator checked them against `PROTOCOL.md`. All 45 conform: 64 bytes, Report ID `0x04`, constant header bytes `0x01`–`0x08`, zero padding at `0x0C`–`0x0D` and `0x11`–`0x3F`, differences from the base report only at the variable offsets (effect `0x09`, brightness `0x0A`, RGB `0x0E`–`0x10`), speed byte `0x0B` always preserved, and the final step byte-identical to the base report. Holds are 220/180/220/180 ms (800 ms total flashes). The temporary example was removed; a permanent byte-level conformance test now guards the same invariants in `src/notify.rs`.
- Known deviation from the desired semantics in issue #9 (wire format is conformant; the pattern itself is not yet the requested one): the committed pattern forces Static at 100% brightness for the flashes, uses an Off gap between flashes, and only preserves the saved speed. Issue #9 asks for alerts that run only on the Static effect, alternate the current color with the alert color without an Off gap, use faster timings, and change color only.

## Verification

| System | Commit | Checks run | Result |
| --- | --- | --- | --- |
| Linux (Ubuntu CI) | `69668a1` (base) | `cargo fmt --all --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test --all-targets`, `cargo build --release`, Rust 1.88.0 and stable | Pass |
| Windows (local, `stable-x86_64-pc-windows-gnu`) | `3e74705` | Same four checks for the settings core (76 tests on Windows); release build repeated at `9164d5f` | Pass |
| Windows (local, `stable-x86_64-pc-windows-msvc`) | `8482595` | Same four checks (77 tests); `--list` smoke test runs (no Husky device attached on this machine) | Pass |

Feature-specific verification:

- GUI Notifications page compiles and passes clippy/tests; it is not yet exercised interactively on a desktop session.
- Antigravity and Cursor scripts were re-run with stubbed payloads and a stub `huskynext` after adding `--from`: logs show `--notify error --from antigravity`, `--notify complete --from antigravity`, `--notify attention --from antigravity`, and `--notify error --from cursor`, with the expected JSON responses.
- OpenCode plugin syntax re-checked after adding `--from opencode`; Claude Code hooks JSON validated only (upstream-docs based, not run live).
- CLI smoke test on Windows: `--notify complete --from opencode` exits 0 with an ignored message while OpenCode is disabled by default. A no-source manual attempt reached the HID write with the default candidate (no saved device on this machine) and failed with a WriteFile error; see blockers.
- Offline HID report capture (no keyboard attached): all 45 reports from the committed pattern conform to `PROTOCOL.md` as detailed in Current state; the same invariants are now asserted by the permanent test `pattern_reports_change_only_variable_bytes_and_restore_the_base_report`.
- Real-keyboard `--notify` on Arch Linux reported working by the user on 2026-12-14; the code on that machine included uncommitted local changes, so this does not verify any specific commit (see Work in progress).

## Work in progress

- Issue #9 (alert pattern: Static-only, fast color-only pulses): deferred. The implementation work from 2026-12-14 exists only as uncommitted local changes on the Arch Linux notebook and is not accessible from this machine. No pattern code was changed in this session, deliberately, to avoid diverging from that work. Next step is to commit and review those changes on the notebook, then re-run the checks there.
- Issue #8 (automatic install/remove of harness integrations): open, not started.
- Apart from the deferred notebook changes above, there is no work in progress in this checkout.

## Next steps

- On the Arch Linux notebook: pull/rebase `beta` (this session pushed a test commit and this status rewrite), commit the 2026-12-14 local changes, run the full checks there, and push.
- Hardware session (user, at home with the keyboard): retest the issue #9 pattern once it lands — confirm the Static gate behavior, the faster color-only alternating pulses, and the restore on the real device; also run one harness turn end to end.
- Live-verify the Claude Code, Codex, and Cursor integrations (upstream documentation based so far).
- Decide when `beta` is ready to merge or open a pull request into `main`.

## Blockers and gaps

- The issue #9 pattern is unverified on hardware because it has not landed: it exists only as uncommitted work on another machine. The basic `--notify` path is user-reported working on a real keyboard under Arch Linux (2026-12-14), but with uncommitted code, so a committed, hardware-tested state still depends on landing that work and retesting.
- Claude Code, Codex, and Cursor integrations remain unverified live (upstream documentation based); Antigravity and OpenCode were verified with stub binaries. The user-reported Arch run exercised `--notify` manually on hardware, not a live harness turn end to end, and its exact code is not yet committed.
- Arch Linux remains covered only as generic Linux through Ubuntu CI for automated checks; the Arch hardware report above is user-reported, not CI evidence.
