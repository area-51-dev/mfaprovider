# ADR-0054: Merging a group of same-named folders in one go

- Status: proposed
- Date: 2026-12-24
- Related tasks: TASK-0081
- Related ADRs: ADR-0039 (merging folders), ADR-0030 (the folder editor), ADR-0034 (sync targets)

## Context
ADR-0039 merges one folder into another that the person picks. When the vault holds the same name three or more times — which testing produced from a half-done merge plus a sync round — the flow combines two folders per round: three folders need two merges, and each round's preview sees only two of them, so identical accounts spread over the group are not all offered. The user's rule: every folder with the same name is shown, and one merge leaves one folder.

## Decision
- The merge screen lists **every** folder with the opened folder's name (ignoring case and outer spaces), says which one stays and which are merged in, and the person picks the folder that stays — any folder, as ADR-0039 has it.
- **One merge consolidates the whole group**: every folder of the name except the chosen one goes into it. When the chosen folder has a different name, the whole group still goes into it, and the screen says so before anything happens.
- Core: `plan_folder_merge` and `merge_folders` take a **list of sources**; the preview finds identical and similar accounts **across all sources and the keeper together**, so duplicates spread over the group collapse or are offered in one question. The preview's account count covers every account whose folder is in the union of the sources' folder trees, subfolders that come along included — the count the single-source merge already promised but under-reported.
- Subfolders keep ADR-0039's rule and extend it: a subfolder with the same name merges into the matching one of the folder that stays; when none exists, the first source's subfolder is placed under the keeper and the next source's same-named subfolder merges into **that** one, so the group ends with one subfolder, not one per source.
- One history note per merge: the single-source text is unchanged; a group says how many folders went in.
- The group on screen is by name only; the look-alikes warning groups by name under one parent (TASK-0051). A merge opened from a warning may therefore show a few more folders than the warning listed — the screen shows exactly what will merge, and nothing merges without the preview and the confirmation.

## Options not taken
- Merging pair by pair from the screen (what happens today): N folders need N−1 rounds, and each round's preview misses duplicates in the other folders.
- Doing the rounds in one service call without changing the core: a failure between rounds leaves the vault half-merged in memory, and the combined preview still needs every source at once — the core must see the group.
- Merging same-named folders automatically at join: rejected before, in ADR-0039; they may be separate on purpose, and a wrong guess deletes things on every device.

## Consequences
+ One question and one action for any number of doubles; duplicates across the whole group are offered at once.
+ The emptied folders are all deleted with deletion markers, so the merge syncs as one change (ADR-0034).
- The merge screen's group is by name, so same-named folders under different parents are shown together even though the warning treats them as separate doubles.
- A folder that stays keeps its name, look and sync target; everything else in the group is deleted, and a deletion of a duplicate reaches every device (as ADR-0039).