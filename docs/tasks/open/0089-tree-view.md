# TASK-0089: A tree mode for folders, collapsed on the phone

- Status: open
- Created: 2026-12-30
- Updated: 2026-12-30
- Version: —
- Related ADRs: none

## Goal
The user asked for a tree mode instead of the current folder structure on the PC, and for the same thing on the phone in a collapsed mode: "can we please provide a 'tree mode' instead of the current folder structure? it can also be used on the phone, in a the collapsed mode?" Today the list shows root accounts plus folder cards, and opening a folder drills into it; nested folders exist in the core (`parent`, used by merges and placements) but `FolderView` does not expose the parent, so the screens cannot draw a hierarchy.

## Acceptance criteria (draft; adjusted with the user's answers)
- [ ] `FolderView` exposes the parent folder, and the generated IPC types are regenerated.
- [ ] A tree view draws folders and accounts as one indented, expandable hierarchy: folder rows with an expand arrow and the account count, account rows under them, root accounts at the end or the top (as decided).
- [ ] The desktop gets the tree as an alternative view: a per-device setting, off by default so the list stays the default; the phone can use the same tree, collapsed to folder rows that expand on tap.
- [ ] The tree keeps the list's abilities that matter: search filters it, drag and drop moves accounts and folders, selection and the account menu work on tree rows.
- [ ] Expand/collapse state lasts for the session; accounts without a folder sit at the end of the tree, under the folders.
- [ ] Tests for the tree building (nesting, empty folders, cycles refused by the core already), the toggle and the collapsed phone mode.

## Decisions & notes (append-only, dated)
- 2026-12-30: Created from the user's request. Findings: the core models nested folders (`changes.rs` `parent`) and refuses cycles; `FolderView` (generated) has id, name, color, icon, account_count, sync_target — no parent — so exposing it is a ts-rs regen, not a format change. The current drill-in list stays as the other view; nothing is removed.
- 2027-01-01: The user chose a toggle with the list staying the default on desktop; the phone uses the same tree collapsed. Root accounts sit at the end of the tree; expand state lasts for the session.

## Progress log (append-only, dated)
- 2027-01-01: Scoped after the user's answers.

## Next step
After TASK-0088 (the tree shows its icons): expose the folder parent in `FolderView`, build the tree component and the toggle, collapsed on the phone.