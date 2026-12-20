# TASK-0053: Each sync gets its own status icon and "Sync now" button

- Status: done (shipped in the 0.1.0-0.11.2 line; closed in TASK-0070 on 2026-12-20)
- Created: 2026-12-07 (written after the work began; the user asked for it on 2026-12-06 and the file was missed)
- Updated: 2026-12-20
- Related ADRs: ADR-0034 (sync targets), ADR-0032

## Goal
On the Sync screen every sync (target) card shows how its own last sync went, with the same icons and colours as the device-wide icon, and has a button that syncs only that target.

## Acceptance criteria
- [x] Shell: `sync_target_now(target)`; per-target health kept in memory (forgotten on lock); `SyncTargetView.last_synced_ms` and `problem`; full rounds also note every target.
- [x] UI: status line with icon on each card; "Sync <name> now" button; the screen reloads after.
- [x] Tests for each (shell 254+, UI).
- [ ] Seen in the real window and on the phone.
- [x] Version 0.4.0 (with TASK-0051; not committed yet).

## Decisions & notes (append-only, dated)
- 2026-12-07: A single-target sync does not touch the device-wide status or schedule; only full rounds do, so the top-bar icon still means "all targets".

## Progress log (append-only, dated)
- 2026-12-07: Built and tested (core untouched; shell 256 and UI 418 tests, clippy, fmt, typecheck, lint, build clean). Icons moved to `STATE_ICON` in `auto-status.ts` so all places share them.

## Next step
The user tries it in the window; then commit with TASK-0050 and 0051.
