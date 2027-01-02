# TASK-0095: Screens that report the wrong result, and details lost silently

- Status: in-progress
- Created: 2027-01-02
- Updated: 2027-01-02
- Related ADRs: ADR-0044, ADR-0052
- Findings: TASK-0091

## Goal
What the screen says matches what happened (F11, F7, F12, F13).

## Acceptance criteria
- [x] A failed action in the account list shows in the error tone
- [x] Import "Replace" from an export file keeps notes, tags, icon and website
- [x] The duplicate lookup is not restarted by the one-second refresh
- [x] A folder merge does not drop an account whose website or icon image differs
- [x] Tests for each

## Decisions & notes (append-only, dated)
- 2027-01-02: Planned from the TASK-0091 review. Own minor version when finished.

## Plan
1. `EntryList.tsx`: the notice holds its tone; `run` sets error or success.
2. `entries.rs` `replace_entry`: take the file's extra fields when it has them; never blank an
   existing field with an empty one.
3. `EntryList.tsx`: key the lookup on what it reads (ids, names, folders), not on the new arrays.
   Record the result in TASK-0084 (initial load freeze).
4. `folder_merge.rs` `looks_the_same`: compare `website` and `icon_image` too.

## Progress log (append-only, dated)
- 2027-01-02: Task created with the plan; no code changed.
- 2027-01-02: Error tone and merge comparison fixed with tests.
- 2027-01-02: Done in 0.17.0, not committed. Whether the lookup restart caused the TASK-0084 freeze is not
  checked.

## Next step
Check against TASK-0084, then move to done.
