# TASK-0051: Warn when the vault holds look-alike accounts or folders

- Status: done (shipped in the 0.1.0-0.11.2 line; closed in TASK-0070 on 2026-12-20)
- Created: 2026-12-06
- Updated: 2026-12-20
- Related ADRs: ADR-0039 (merging folders), ADR-0034

## Goal
After a sync (or any change) the list says when accounts hold the same code, or folders share a name, so the user can compare and merge or delete. Always accurate, nothing stored: the warning is computed from the vault when the list loads and goes away when the doubles do. Shows names only, never secrets.

## Acceptance criteria
- [x] Core: `VaultData::look_alikes()` -> groups of accounts with the same code source (type, secret, params) and groups of folders with the same name under the same parent; tests.
- [x] Shell: command `look_alikes` returns names and counts only.
- [x] UI: a warning banner on the list naming the doubles; hidden when none, and while searching.
- [x] Tests with each behavior; clippy, fmt, typecheck, lint green.
- [x] Version: 0.4.0 (0.3.0 was the cloud-app status, TASK-0050).
- [x] Core: `older_exact_copies()` (identical in issuer, account, notes, tags, icon; older = last edited, then created, then earlier in the list); shell view carries `edited_ms` and `older_copy`.
- [x] UI: each row shows when it was last edited; checkboxes on every row, "Tick the older exact copies" (only pre-ticks), "Delete selected (N)", "Untick all"; one confirmation naming the count; a stronger question ("Delete all copies") when the ticks would remove every member of a group.
- [ ] Seen in the real window: warning shows on the PC's doubled folder and clears after deleting the double.

## Decisions & notes (append-only, dated)
- 2026-12-06: User asked "at least create a warning when similar codes and/or folders are synced". Chosen: a stateless check on list load rather than a stored notice after a round, so it also covers doubles made by a merge, an import or a move. Merging accounts automatically is not done (could be different accounts).

- 2026-12-08: User asked for batch deletion. Decided: no "accept left/right" or "keep this one" buttons (the same as deleting the other). Instead a select mode; the newer copy is the one edited last; "Tick the older exact copies" only pre-ticks and deletes nothing; ticking every member of a group needs an extra question. Names can differ inside a group (grouping is by code source), so the shortcut ticks nothing for such a group.

## Progress log (append-only, dated)
- 2026-12-06: Started; found `same_code_source` in `folder_merge.rs` to reuse.

- 2026-12-06: Built: core `look_alikes.rs` (5 tests), shell `look_alikes` command and `LookAlikesView` (names and counts only, 2 tests), UI `LookAlikesNotice` in `EntryList` (root view, not while searching; refetched when the list changes), 2 UI tests. Core 341, shell 249, UI 411 tests; clippy, fmt, typecheck, lint, build clean. Not built: a notice tied to the moment of a sync round; accounts doubled inside different folders only show as "hold the same code".

- 2026-12-07: Changed on the user's feedback: the warning is closed by default; each group lists its members with their folder (accounts) or account count (folders) and a "Delete this" button with a yes/no question (deleting a folder keeps its accounts). Also fixed duplicate React keys (two groups with the same name). View is now groups of members with ids (`LookAlikesView`). Core 341, shell 256, UI 418 tests green.

- 2026-12-08: Also added the sync source to each row (sync name or "this device only"). Built the core and shell part of the select mode (core 345 tests incl. 4 new, shell 259); UI next, tests first.

- 2026-12-08: Built the UI: `LookAlikesNotice` takes one `onDelete({accounts, folders})`; rows show "edited ..." (`lib/time-ago.ts`, exact time on hover); Select / Tick the older exact copies / Delete selected (N) / Cancel; one question with the count, "Delete all copies" when a whole group is ticked; `EntryList` deletes accounts then folders and says how many. Core 345, shell 259, UI 431 tests; clippy, fmt, typecheck, build clean.

- 2026-12-08: On the user's request the checkboxes are always on: no "Select" button and no per-item "Delete this" (one ticked row plus "Delete selected (1)" does the same, with the same question). UI 430 tests green, typecheck and build clean.

## Next step
The user looks at the select mode in the PC window (dev app reloads on its own), then decides on commit. Still to see: the warning on the doubled folder and after deleting the double.
