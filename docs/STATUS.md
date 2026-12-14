# Status

Living state of the project. Rewritten at the end of each session; not an append-only log.

## Current state

- Version 0.1.0 released. Unreleased changes contain the repository structure adoption and the Windows clippy fix; no application behavior changed.
- Base structure is in place for new feature work: project `AGENTS.md`, `docs/` (`INDEX.md`, `ARCHITECTURE.md`, this file, `PROTOCOL.md`), `.gitattributes`, completed `.gitignore`, README pair, and `CHANGELOG.md` with an `[Unreleased]` section.
- Issue-tracked workflow adopted: #2 (bootstrap), #3 (Windows clippy fix), and #4 (Windows CI) are the reference issues for this session.

## Verification

| System | Commit | Checks run | Result |
| --- | --- | --- | --- |
| Linux (Ubuntu CI) | `ee4d9ad` | `cargo fmt --all --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test --all-targets`, `cargo build --release`, Rust 1.88.0 and stable | Pass |
| Windows (local, `stable-x86_64-pc-windows-gnu`) | `f917a29` | Same four checks; 54 library + 7 binary tests pass (1 Unix-only permission test is not compiled on Windows) | Pass |
| Windows (CI, MSVC) | `ee4d9ad` | Same four checks, Rust 1.88.0 and stable | Pass |

Docs-only commits after `ee4d9ad` do not change code; CI re-ran on push for that state.

## Work in progress

- None. This rewrite closes the adoption session (issue #2).

## Next steps

- New features: open a dedicated issue per logical unit before implementing, then record verification here at the end of the session that lands them.

## Blockers and gaps

- Hardware lighting control is not verified automatically on either system; tests cover device selection and report validation with fake candidates, and a real keyboard test remains manual.
- On the Windows development machine used this session, the default MSVC toolchain has no locally installed linker, so local MSVC runs are unverified there; local evidence is the GNU toolchain run above, and MSVC evidence is the Windows CI job.
- Arch Linux is covered only as generic Linux through Ubuntu CI; no Arch-specific local verification is recorded.
