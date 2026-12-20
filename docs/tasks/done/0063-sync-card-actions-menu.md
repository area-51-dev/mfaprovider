# TASK-0063: A menu for the less used actions of a sync card

- Status: done
- Created: 2026-12-20
- Updated: 2026-12-20
- Related ADRs: ADR-0034 (sync targets), ADR-0044 (notices)

## Goal
A sync card shows ten buttons in a row of its own (Sync now, Rename, Make default, Show secret, Change password, File fingerprint, Turn off, soon Reconnect). Keep **Sync now** and the status in view, and move the rest into one "More" menu. Choosing an item opens its form under the card, one at a time.

## Acceptance criteria
- [x] A dropdown menu component (`@base-ui/react` menu, like the context menu) with an accessible trigger "More actions for {name}", keyboard use, and a destructive item for Turn off sync.
- [x] The card shows Sync now, the status and the open action only; the items are Rename, Make default (when there are several), Show sync secret, Change sync password, Show file fingerprint, Reconnect to file (TASK-0062), Turn off sync.
- [x] Each action's form opens under the card and closes with Cancel or when done; only one is open at a time.
- [x] Existing behaviours and their tests keep working (tests open the menu first); a test per item.
- [x] `docs/sync.md` and `scripts/check.sh` green.

## Decisions & notes (append-only, dated)
- 2026-12-20: A menu, not icon-only buttons: eight icons need a legend, and icon buttons need names and hover text to be usable on a phone; a menu says what each does and is one tap more.
- 2026-12-20: Turn off sync is last and in the error colour; it still asks for the device password, as before.

## Progress log (append-only, dated)
- 2026-12-20: Task created.
- 2026-12-20: Built and checked: `dropdown-menu.tsx`, the five actions turned into panels opened by the menu, the card shows Sync now and the menu; existing tests open the menu first, 2 new. Version 0.10.0. Not yet seen in a window or on the phone.

- 2026-12-20: Housekeeping: closed and moved to `done/`. Built, committed and shipped in the versions up to 0.11.2; the user has used the result on PC and phone. No separate try-out was recorded for every criterion.

## Next step
None.
