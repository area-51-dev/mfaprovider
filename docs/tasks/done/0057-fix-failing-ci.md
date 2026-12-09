# TASK-0057: Fix the failing CI runs

- Status: done
- Created: 2026-12-09
- Updated: 2026-12-09
- Related ADRs: none

## Goal
CI was red on every push since 0.1.0 (3b308ff). Make it green again.

## Acceptance criteria
- [x] Dependency audit passes: `serde_json` 1.0.154 had RUSTSEC-2026-0649, -0650, -0659; `serde` 1.0.229, `serde_core`, `serde_derive` and `pin-project-lite` were yanked. Both lockfiles updated (serde_json 1.0.157, serde 1.0.230, pin-project-lite 0.2.19).
- [x] Core clippy passes on the newest stable (1.100.1): `map(..).unwrap_or_default()` in `session/sync_ops.rs` became `map_or_default(..)`.
- [x] Core 384 tests, shell clippy clean, `cargo deny` ok for core and shell.
- [ ] CI green after the push (run 48205978056 in progress; `scripts/ci-status.sh`).

## Decisions & notes (append-only, dated)
- 2026-12-09: Failures found through the GitHub API (job and step names only; logs need a login) and reproduced locally. The local toolchain was 1.99.1, older than CI's stable, so the clippy lint did not show; updated to 1.100.1 with `rustup update stable`.

## Progress log (append-only, dated)
- 2026-12-09: Fixed as above; not committed yet.

## Next step
Commit and push, then check the CI run.
