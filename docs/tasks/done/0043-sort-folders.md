# TASK-0043: Folders can be reordered

- Status: done (shipped in the 0.1.0-0.11.2 line; closed in TASK-0070 on 2026-12-20)
- Created: 2026-12-03
- Updated: 2026-12-20
- Related ADRs: ADR-0018 (list order is per device), ADR-0030

## Goal
Folders are reordered by a drag handle, as accounts are. The order is this device's own, like the account order.

## Acceptance criteria
- [x] Core and shell: move a folder to a position among its siblings, with tests.
- [x] UI: drag handle on folder cards; dropping on another folder takes its place.
- [ ] Tried by the user.

## Decisions & notes (append-only, dated)
- 2026-12-03: Requested by the user. Order stays per device (ADR-0018), not synced.

## Progress log (append-only, dated)
- 2026-12-03: Task created.
- 2026-12-03: Built: `move_folder` (core, session, command), grip on folder cards, drop on another folder takes its place. Checks green. Not seen in a real window; no new phone build yet.

## Next step
User tries it on the PC and the phone (new build installed 2026-12-03, ~22:00).
