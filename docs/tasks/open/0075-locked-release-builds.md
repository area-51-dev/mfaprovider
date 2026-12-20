# TASK-0075: Release builds refuse an out-of-date Cargo.lock

- Status: in-progress
- Created: 2026-12-21
- Updated: 2026-12-21
- Related ADRs: ADR-0050
- Review findings: F-29 (TASK-0013, third pass)

## Goal
Every build job of the release workflow first runs `cargo metadata --locked` on the shell manifest, so a stale lockfile stops the release instead of being updated in the build.

## Acceptance criteria
- [x] (written, not yet run in the workflow) windows, linux, fedora and android jobs run the check before building

## Decisions & notes (append-only, dated)
- 2026-12-21: Part of the release preparation (TASK-0066); the user asked for all findings of the third review pass to be addressed before the first release.

## Progress log (append-only, dated)
- 2026-12-21: Task created.
- 2026-12-21: Each of the four build jobs runs `cargo metadata --locked` on the shell manifest before the Tauri build (the Tauri CLI has no portable way to pass `--locked` to Cargo on Android).

## Next step
See the first dry run; then move to done.
