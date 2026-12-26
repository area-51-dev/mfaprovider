# TASK-0080: One conflict view for every doubled thing

- Status: in-progress
- Created: 2026-12-24
- Updated: 2026-12-24
- Related ADRs: ADR-0039 (merging one folder into another); related task: TASK-0051 (the look-alikes warning)

## Goal
When the vault holds the same code or the same folder name twice, one view lists **every** doubled folder and account — not just the first pair — and offers the way out for each: merging folders through the existing merge flow, deleting either through the existing look-alikes selection. Done when the "Two folders are called X — Merge them…" banner is gone and the look-alikes notice carries the merge action for every folder group.

## Acceptance criteria
- [ ] One view (the look-alikes notice) lists every folder-conflict group and every account-conflict group.
- [ ] Every folder group offers a merge action that opens the existing merge flow for one of its folders.
- [ ] The first-pair-only "Two folders are called X" banner is removed, and `foldersSharingAName` goes with it if nothing uses it.
- [ ] Tests cover the listing and the merge action; typecheck, lint and the test suite pass.

## Decisions & notes (append-only, dated)
- 2026-12-24: Created from the user's TASK-0078 test pass: with two folder conflicts, the banner showed them one at a time (it returns the first pair only), while the look-alikes notice — which lists all groups — starts collapsed and offered deletion only, no merge. The user asked for a unified conflict view listing all conflicting codes and folders. The notice becomes that view; the banner is redundant. The merge action hands the folder's id back to the entry list, which opens the existing merge flow for it (the same thing the banner did).

## Progress log (append-only, dated)
- 2026-12-24: Task created.
- 2026-12-24: Implemented. `LookAlikesNotice` takes an `onMerge` prop; every folder group gets a "Merge these folders…" button beside its title, handing the group's last folder's id to the entry list, which opens the existing merge flow for it (`onEditFolder(folder, true)`) — the same thing the banner did. The "Two folders are called X — Merge them…" banner, its `twins` lookup and `foldersSharingAName` are removed (`sameName` stays — MergeFolder uses it). Tests: the notice test's `show()` returns an `onMerge` spy; a new notice test (the merge button on folder groups only, called with the last folder's id) and a new entry-list integration test (the button opens the merge flow for the folder named twice). Frontend 505 tests pass, typecheck and lint clean. Not committed.

## Next step
User testing together with the TASK-0078 recheck: with two or more folder conflicts, the notice (it starts collapsed) should list every group, and each folder group should offer "Merge these folders…". The docs pass of 2026-12-26 covered the unified conflict view (site Help/Accounts wording, docs/sync.md); the version rode with TASK-0078 into 0.14.0. After the user confirms, move to `done/`.