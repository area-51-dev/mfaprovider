# TASK-0052: Device counts in the sync file

- Status: dropped
- Created: 2026-12-06
- Updated: 2026-12-20
- Related ADRs: ADR-0042 (proposed)

## Goal
The Sync screen says how many devices sync with a file and how many hold its latest state, from two fields kept inside the encrypted body.

## Acceptance criteria
- [ ] ADR-0042 accepted (or replaced by option 3) by the user.
- [ ] Core: the fields, merge rules and slot claiming with collision handling; tests.
- [ ] Spec `docs/specs/sync-format-v1.md` updated.
- [ ] Sync screen shows the counts with "at least" wording.
- [ ] Tests, clippy, fmt, typecheck, lint green; version minor raised.

## Decisions & notes (append-only, dated)
- 2026-12-06: Blocked on the user's choice between masks (option 2) and a token list (option 3), and on whether the acknowledgement writes are acceptable.

## Progress log (append-only, dated)
- 2026-12-06: Design written as ADR-0042; nothing built.

- 2026-12-20: Housekeeping: moved to `done/` (dropped, see 2026-12-06).

## Next step
None.
