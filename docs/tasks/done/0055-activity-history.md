# TASK-0055: Activity history (what happened, and what each sync did)

- Status: done (shipped in the 0.1.0-0.11.2 line; closed in TASK-0070 on 2026-12-20)
- Created: 2026-12-08
- Updated: 2026-12-20
- Related ADRs: ADR-0043 (accepted), ADR-0038, ADR-0034

## Goal
The person can open a history and see, newest first: when each sync ran and what it did (per sync target: what came in, what went out, what was removed, or why it failed), and when accounts and folders were added, edited, moved or deleted. Never a secret in it.

## Acceptance criteria
- [x] ADR-0043 accepted (where it is kept, what is in an event, how long).
- [x] Core: a merge reports what it changed (accounts and folders added, updated, removed), by name; tests.
- [x] Core: bounded, encrypted history kept with the vault; tests for bounds and for "no secrets in an event".
- [x] Events in the core: sync rounds and joins (came in / to send, by name; a round with nothing new takes one refreshed line), account added/edited/moved/deleted, folder added/edited/renamed/deleted/merged/placed, import, password change. Reordering and counter use are not noted (noise).
- [x] Events from the shell: a failed sync round (why), per target; the reason is a fixed sentence, never file content.
- [x] Shell command to read the history and one to clear it; UI screen (menu: History) with a clear button that asks first.
- [x] Tests with each behavior; clippy, fmt, typecheck, lint green; version 0.5.0 (0.4.0 was TASK-0051/0053).
- [ ] Seen in the real window and on the phone: a sync lists what came in and what it sends; a failure names its reason.

## Decisions & notes (append-only, dated)
- 2026-12-08: Asked for by the user while checking a OneDrive sync they could not verify ("I don't know what the sync process did"). Motive: make every sync explain itself.

- 2026-12-09: User confirmed ADR-0043: per device, 500 events, deleted names kept (clear button).

## Progress log (append-only, dated)
- 2026-12-08: Created. Nothing built yet.

- 2026-12-09: Built in the core: `changes.rs` (`Merged.came_in` / `went_out`: accounts and folders added, updated, removed, by name; `Entry::label`), `history.rs` (`History`, 500 events, unknown kinds read as vault events), payload key `history` (local only, never in the sync file). Core 360 tests, clippy clean. Not yet: recording events in the session, shell commands, UI.

- 2026-12-09: Events recorded in `session.rs` and `session/sync_ops.rs` (`Event::sync_round`); `History::record_refreshing` keeps repeated quiet rounds to one line. A quiet round is kept in memory and saved with the next save; a round that changed something saves at once. Core 382 tests (11 + 7 new for events), clippy and fmt clean.

- 2026-12-09: Shell `history` / `clear_history` (`history_service.rs`), failure events from `target_ended` (`note_sync_failure`; same failure again only renews the time), UI `HistoryScreen` in the side menu. Core 384, shell 267, UI 437 tests; clippy, fmt, typecheck, lint, build clean. Version set to 0.5.0.

## Next step
The user looks at the History screen in the PC window (dev app reloads on its own; the Rust side rebuilds), then decides on commit and on the phone build.
