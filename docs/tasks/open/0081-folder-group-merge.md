# TASK-0081: Merging a whole group of same-named folders in one go

- Status: in-progress
- Created: 2026-12-24
- Updated: 2026-12-24
- Related ADRs: ADR-0039 (merging folders); ADR-0054 (group merge, proposed); related task: TASK-0080 (the unified conflict view)

## Goal
When the vault holds the same folder name two or more times — testing produced three "Work" folders from a half-done merge plus a sync round — the merge screen shows **all** of them, the person picks the folder that stays, and **one** merge consolidates the whole group. Today the flow combines two folders per round, so three folders need two merges, and each round's preview sees only two of them.

## Acceptance criteria
- [ ] Core: `plan_folder_merge` and `merge_folders` take a list of sources; identical and similar accounts are found **across all sources and the keeper together**; subfolders of several sources converge on one; validation refuses a folder inside another source.
- [ ] The merge screen lists every folder of the name, says which stays and which are merged in, and one confirmation consolidates them; a lone folder merges into a chosen folder exactly as before.
- [ ] One history note per merge; the single-source text is unchanged, a group says how many folders went in.
- [ ] Tests at every layer; fmt, clippy, typecheck, lint and all suites pass.

## Decisions & notes (append-only, dated)
- 2026-12-24: Created from the user's TASK-0078 test pass: "ALL (no matter how many) with the same name should be shown and only 1 of them should exist afterwards." ADR-0054 (proposed) records the design: sources become a list everywhere; the merge screen shows the group by name and merges it into the chosen folder; a keeper with a different name takes the whole group. The group on screen is by name only, while the look-alikes warning groups by name under one parent — the screen shows exactly what will merge, so nothing happens unseen.
- 2026-12-24: `accounts_moved` now counts every account whose folder sits in the union of the sources' folder trees, so accounts in a reparented subfolder that comes along are counted too. The plan text always said "or one inside it"; no test asserted the old (smaller) count, and the old count was already wrong for a single source with subfolders.

## Progress log (append-only, dated)
- 2026-12-24: Task and ADR-0054 created.
- 2026-12-24: Implemented at every layer. Core: `plan_folder_merge`/`merge_folders`/`merge_shape` take `sources: &[EntryId]`; validation refuses a missing source or keeper (NoFolder), a keeper inside a source, a source that is the keeper, or one source inside another (FolderCycle). `merge_shape` seeds `merged` with every source→keeper pair and tracks folders reparented under the keeper during the run, so a later source's same-named child finds them as its twin instead of becoming another double — subfolders converge on one regardless of order. History: a single source keeps "Merged folder X into Y", a group says "Merged {n} folders into Y", empty sources are a no-op. 450 core tests green (6 new), fmt + clippy clean. Shell: `folder_service.rs` and both commands take `sources: Vec<String>`; 311 shell tests green (1 new: a group of folders merges into one in a single call), fmt + clippy clean; no DTO change, so the generated TypeScript is unchanged. UI: the merge screen lists every folder of the name with its account count and a stays/merged-in mark, the heading counts the group, and preview and merge pass every source; a lone folder behaves exactly as before. `MergeFolder.test.tsx` gained the group test and the different-name keeper test.

## Next step
Run the frontend checks (test, typecheck, lint), restart the dev app for the user's retest with the three-"Work"-folder vault state, then finish with TASK-0078/0080: docs, accept ADR-0052 + ADR-0054 after the user's pass, move the tasks to done/, version bump, commit + push.