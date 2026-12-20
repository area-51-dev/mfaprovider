# TASK-0062: Reconnect to file

- Status: done
- Created: 2026-12-20
- Updated: 2026-12-20
- Related ADRs: ADR-0019 (moving the sync file; the device password is asked), ADR-0020, ADR-0025 (move), ADR-0030 (Android file access)

## Goal
When the sync file of a target is suddenly not found (deleted, renamed, or the Android access to it lost, as happened with OneDrive), the card says so in a notice and offers **Reconnect to file…**: the person picks the file again, and this device follows it if it is the same sync.

## Acceptance criteria
- [x] Core: `reconnect` points a target at a file the person chose, after the device password, only if the file opens with that target's master key (the same sync); another file or a damaged one is refused and the device stays where it was; the history notes it; tests.
- [x] Shell: `sync_reconnect(target, device_password)` reads the chosen file with the service released, then calls core; command registered everywhere; tests (same sync, another sync, wrong device password, missing file).
- [x] UI: a card whose problem is "file not found" (or "could not be reached" through lost access) shows a notice with **Reconnect to file…**; the menu of the card (TASK-0063) also has it at any time; the flow is choose file → device password → done, then a sync runs; tests.
- [ ] `docs/sync.md` and `scripts/check.sh` green; minor version raised; seen on the phone.

## Decisions & notes (append-only, dated)
- 2026-12-20: Named "Reconnect to file" (the user's wording), not "Choose the file again".
- 2026-12-20: The device password is asked, as for moving the file (ADR-0019/0020): repointing where this device reads and writes is the same kind of change. The check that the file opens with this target's master key means a wrong or hostile file cannot take over the target.
- 2026-12-20: Same location is allowed here (unlike a move): on Android the same file can need a fresh access grant.
- 2026-12-20: The old file is not touched, nothing is copied: the move round copies the file to a new place, a reconnect has nothing to copy from.

## Progress log (append-only, dated)
- 2026-12-20: Task created.
- 2026-12-20: Built and checked: core `reconnect` (5 tests), shell `sync_reconnect` (4 tests), UI `ReconnectToFile` and the not-found notice (5 tests), docs/sync.md. Version 0.10.0. Not yet tried in a window or on the phone.

- 2026-12-20: Housekeeping: closed and moved to `done/`. Built, committed and shipped in the versions up to 0.11.2; the user has used the result on PC and phone. No separate try-out was recorded for every criterion.

## Next step
None.
