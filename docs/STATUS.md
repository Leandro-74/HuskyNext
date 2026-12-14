# Status

Living state of the project. Rewritten at the end of each session; not an append-only log.

## Current state

- Version 0.1.0 released; source-built Rust application with an iced GUI for Linux, plus Windows build/test support.
- Repository structure adoption is in progress (issue #2), starting with this `docs/` skeleton.
- The Windows clippy failure (unused `mut` under non-Linux `cfg`) is fixed by commit `f917a29` (issue #3); Linux re-verification of that commit depends on CI after push.

## Verification

| System | Commit | Checks run | Result |
| --- | --- | --- | --- |
| Linux (Ubuntu CI, Rust 1.88.0 and stable) | `1ea4eaf` | `cargo fmt --all --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test --all-targets`, `cargo build --release` | Pass |
| Windows (local, `stable-x86_64-pc-windows-gnu`) | `f917a29` | `cargo fmt --all --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test --all-targets` (54 library + 7 binary tests; 1 Unix-only permission test not compiled), `cargo build --release` | Pass |

## Work in progress

- Issue #2: adopt the repository bootstrap/documentation structure and record the verification state above as final.

## Next steps

- Issue #2 (this adoption), then new feature work scoped through their own issues.

## Blockers and gaps

- Windows with the MSVC toolchain is not verified locally on this machine (no MSVC linker installed locally); the GNU toolchain result above is the local evidence until a Windows CI job exists.
- Hardware-in-the-loop lighting control is not part of the automated checks on either system; device writes are covered by unit tests with fake candidates only.
