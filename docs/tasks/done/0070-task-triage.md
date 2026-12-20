# TASK-0070: Triage the old in-progress tasks

- Status: done
- Created: 2026-12-20
- Updated: 2026-12-20
- Related ADRs: none

## Goal
`docs/tasks/open/` holds many tasks marked in-progress whose only remaining step is "the user tries it" or "commit". Their work has been built, committed and shipped over versions 0.1.0 to 0.11.2. Go through them with the user and move each finished one to `done/`, so the resume protocol reads only live work.

## Acceptance criteria
- [x] Each task below is either moved to `done/` (Status: done, a version noted) or given a real, current Next step.

## Decisions & notes (append-only, dated)
- 2026-12-20: Housekeeping already moved 0052, 0058-0065, 0068 and 0069 to `done/`.
- 2026-12-20: Probably finished (remaining step is only "user tries it" or "commit"): 0025, 0026, 0027, 0031, 0032, 0034, 0035, 0036, 0039, 0041, 0042, 0043, 0044, 0045, 0047, 0048, 0050, 0051, 0053, 0055, 0056. Ask the user in one question; do not close on a guess.
- 2026-12-20: Really still open, keep: 0010 (more importers), 0011 (encrypted export, not started), 0012 (biometric prompt, secrets-in-logs review), 0013 (security review and release, follows 0066), 0017 (sync phase 1; password managers review), 0030 (OneDrive truncation suspicion, may be answered by the later work: check), 0033 (side menu: update check and signing ADR-0031), 0037 and 0040 (ADR-0037 phases 3-4 wait for a go-ahead), 0038 (plugin spike, ADR-0035 undecided), 0046 (Android widget, not started), 0054 (OneDrive Graph upload: Azure app registered; redirect URIs and ADR to do), 0066 (release pipeline).

## Progress log (append-only, dated)
- 2026-12-20: Task created.
- 2026-12-20 (user): the "probably finished" list was confirmed and moved to `done/`; the files do not record exact versions, so they say "0.1.0-0.11.2 line".

## Next step
Done. Nothing left to triage.
