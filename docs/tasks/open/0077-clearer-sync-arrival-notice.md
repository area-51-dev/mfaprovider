# TASK-0077: Say what arrived in the "changes arrived" notice

- Status: in-progress
- Created: 2026-12-21
- Updated: 2026-12-21
- Related ADRs: ADR-0043 (history)

## Goal
After unlocking, the notice "Changes from another device arrived." gives no source and no content, and "See sync" opens the Sync screen, which does not explain it either. The notice names the sync source and what came in (taken from the history entry the round already wrote), and its button opens the History screen.

## Acceptance criteria
- [x] The notice lists, per source that brought changes, its name and what came in.
- [x] The button opens History, where the full entry is.
- [x] If the history cannot be read, the old sentence is still shown.
- [x] Tests cover both.

## Decisions & notes (append-only, dated)
- 2026-12-21: User saw the notice on a phone; the cause was not recorded, so the exact event is unknown. The history keeps "Came in: ..." lines per sync round, so no new data is stored.

## Progress log (append-only, dated)
- 2026-12-21: Found `useUnlockLook` returns only a boolean.

## Next step (done in code; waits for push and the release)
Make `useUnlockLook` return the lines, show them in `OpenVault`, link to History.
- 2026-12-21: The button now opens History at the entries the unlock look wrote (marked, scrolled into view).
- 2026-12-21: Account names in "Came in"/"To send" lines now carry their folders, outermost first ("Work › Mail › Gandi · me"). Marking changed accounts in the list (a "new" dot) is a later task.
