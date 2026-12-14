# Status

Living state of the project. Rewritten at the end of each session; not an append-only log.

## Current state

- Branch `beta` (from `main` at `69668a1`): version 0.1.0 released on `main`; the unreleased changes on this branch add keyboard alerts for agent harness events (issue #5).
- `huskynext --notify complete|attention|error` plays a short lighting pattern on the saved device and restores the previous lighting; documented integrations live in `integrations/` for OpenCode, Antigravity, Claude Code, Codex, and Cursor.
- No application behavior changed outside the new `--notify` command and its patterns.

## Verification

| System | Commit | Checks run | Result |
| --- | --- | --- | --- |
| Linux (Ubuntu CI) | `69668a1` (base) | `cargo fmt --all --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test --all-targets`, `cargo build --release`, Rust 1.88.0 and stable | Pass |
| Windows (local, `stable-x86_64-pc-windows-gnu`) | `b26e982` | Same four checks; 60 library + 10 binary tests pass (1 Unix-only permission test is not compiled on Windows) | Pass |

Feature-specific verification:

- Antigravity: live isolated-workspace run with `agy` 1.5.26 triggered the shipped `Stop` hook script, which issued `--notify complete` to a stub binary; error, idle, and `ask_question` paths were verified with stubbed payloads in Git Bash.
- OpenCode: live isolated-project run with OpenCode v2.4.3 delivered `session.execution.succeeded` to the shipped plugin, which issued `--notify complete` (verified with an absolute stub path; the long-running service does not inherit a later `PATH` change).
- Claude Code, Codex, and Cursor integrations are based on upstream documentation only; those harnesses were not exercised live this session.

## Work in progress

- None. This rewrite closes the session for issue #5 on branch `beta`.

## Next steps

- Try the beta build with the real keyboard: `huskynext --notify complete`, then wire one harness plugin/hook from `integrations/` and confirm the pattern and restore on hardware.
- Decide when `beta` is ready to merge or open a pull request into `main`; GUI notification settings stay a separate issue if wanted.

## Blockers and gaps

- Hardware lighting patterns are not verified on a real keyboard this session; the `--notify` patterns are covered by unit tests and stubbed harness runs only.
- The OpenCode example prefers an absolute binary path because the long-running OpenCode service may have started before `huskynext` was added to `PATH`.
- Local Windows MSVC toolchain remains unverified on the development machine (no local linker); GNU local runs and Windows CI are the evidence. Arch Linux remains covered only as generic Linux through Ubuntu CI.
