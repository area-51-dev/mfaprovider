# TASK-0092: Moving accounts and deleting folders must respect sync targets

- Status: in-progress
- Created: 2027-01-02
- Updated: 2027-01-02
- Related ADRs: ADR-0034, ADR-0059
- Findings: TASK-0091

## Goal
No account stays in, drops silently out of, or enters a sync file against where the app says it is kept (findings F1, F2).

## Acceptance criteria
- [x] Moving an account out of a target deletes it there (tombstone) and recreates it under a new id
- [x] An account moved into a folder has no placement of its own left
- [x] Deleting a folder never changes which target its contents are in
- [x] A second device sees the move; nothing reappears after later rounds
- [x] A move that changes where something syncs asks for confirmation (edit form, drag, bulk move)
- [ ] Written cleanup steps for the user's own data, tried on two test vaults

## Decisions & notes (append-only, dated)
- 2027-01-02: Planned from the TASK-0091 review. Own minor version when finished.
- 2027-01-02: User: asks for a warning with confirmation on moves between syncs; existing data can
  be cleaned up by hand, they are the only user with sync.

## Plan
1. Failing tests first in `session/sync_targets_tests.rs`, with two devices: synced -> device-only,
   target A -> target B, own placement -> folder, delete device-only folder, delete folder on B.
2. `folders.rs`/`targets.rs`: one operation for "put account in folder": note the target before,
   drop the entry's own placement, set the folder, and if the old target was a file and differs,
   recreate the record as `recreate_tree` does (share that code).
3. `delete_folder`: children that become top-level get the deleted folder's placement, and the
   deleted folder's own placement is removed.
4. `export.rs` `import_export` must keep using a plain folder assignment: its records are new and
   its placements refer to their ids.
5. Same check for re-parenting in `edit_folder` (no UI path today, but the command accepts it).
6. Confirmation dialog for every move that changes the target.
7. Existing data: no in-app detection (the user is the only one syncing). Drop own placements of
   accounts inside folders, then recreate the sync files from a checked vault, after an export.
8. `docs/sync.md` and the move/delete texts in the UI say what happens.

## Progress log (append-only, dated)
- 2027-01-02: Task created with the plan; no code changed.
- 2027-01-02: Implemented and tested, not committed. Also found and fixed: a second device re-homed a synced
  account that another device took out of its folder (`keep_in_target`).

## Next step
Write the cleanup steps and try them on two test vaults; the user tries the dialog in the app;
then bump the minor version.
