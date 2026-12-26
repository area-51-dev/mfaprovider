# TASK-0086: Show or hide update notices, and never skip a version's notes

- Status: done
- Created: 2026-12-26
- Updated: 2026-12-26
- Version: 0.15.0
- Related ADRs: none; follows the what's-new decision in TASK-0085

## Goal
The user asked for two things after the 0.14.0 beta: "we need to allow a user to see/ hide notifications (like what's new, and if we decide to add new stuff)" and a minor version bump for the in-app what's-new changes. So: a setting that turns update notices off (the what's-new dialog today, any notice dialog later), and a queue of notes a device missed, so updating past a version without seeing its notes still shows them.

## Acceptance criteria
- [x] Settings gains "Show update notices after an update", on by default, remembered across restarts.
- [x] With it off, no update-notice dialog appears; the About page still lists every version's notes.
- [x] The dialog shows every version the device has not seen, newest first; closing it remembers the newest one, so older missed notes are not shown again.
- [x] Tests cover the setting (parse, screen, dialog gate) and the queue; typecheck, lint and the suites pass.

## Decisions & notes (append-only, dated)
- 2026-12-26: Created from the user's request. The setting lives with the other device settings (`features/settings/settings.ts`, localStorage like the seen version) — it is a device preference, not vault state, and nothing sensitive can leak from it.
- 2026-12-26: The queue replaces "show the current version's notes if unseen": `unseenNotes(stored)` returns every version newer than the stored one (all of them when nothing is stored), newest first. This fixes a real gap: a device that updates from 0.13 to 0.15 without seeing 0.14's notes would never get them.
- 2026-12-26: Version bumped to 0.15.0 for this phase. The what's-new dialog and the About section already shipped inside the 0.14.0 beta release and cannot be unsent; 0.15.0 carries the notice control and the queue, and the standing rule (a WHATS_NEW entry per release) continues.

## Progress log (append-only, dated)
- 2026-12-26: Implemented: `showUpdateNotices` in settings (default on), a checkbox in Settings, `compareVersions`/`unseenNotes` in `whats-new.ts`, the dialog lists every unseen version grouped per version and closes by remembering the newest. Tests updated and passing (whats-new, settings, about suites).

- 2026-12-26: Docs pass of the same day updated the site (index, getting-started, accounts, help, download, privacy), docs/sync.md, docs/threat-model.md, docs/release.md, docs/android.md and the README for the 0.14.0 beta and this feature; the settings list in getting-started and the privacy policy now mention the notice setting and where settings live.

## Next step
None for this task. It ships with version 0.15.0 when that is tagged.