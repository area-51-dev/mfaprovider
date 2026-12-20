# TASK-0072: Copy secrets from native code, flagged sensitive

- Status: in-progress
- Created: 2026-12-21
- Updated: 2026-12-21
- Related ADRs: ADR-0050
- Review findings: F-26 (and F-06) (TASK-0013, third pass)

## Goal
Copying the sync secret (and a code) goes through Rust and Kotlin commands that set the sensitive-content flag on Android and the history and cloud exclusion formats on Windows, and clearing happens from Rust, also on lock and exit. Until then the screen says plainly what a clipboard history may keep.

## Acceptance criteria
- [x] The copy and clear text states that a clipboard history or cloud clipboard may keep the item (interim)
- [ ] Android: the clip carries `EXTRA_IS_SENSITIVE`; Windows: `ExcludeClipboardContentFromMonitorProcessing` and `CanIncludeInClipboardHistory=0`
- [ ] The clear runs from Rust (timer), on lock and on exit
- [ ] Tried by the user on Windows (Win+V) and on the phone

## Decisions & notes (append-only, dated)
- 2026-12-21: Part of the release preparation (TASK-0066); the user asked for all findings of the third review pass to be addressed before the first release.

## Progress log (append-only, dated)
- 2026-12-21: Task created.
- 2026-12-21: Interim done: the confirmation under "Copy secret" says a clipboard history may keep a copy (tested). The native copy is not started: Windows needs Win32 clipboard formats (an `unsafe` dependency in the shell), Android a Kotlin plugin command with `EXTRA_IS_SENSITIVE`; neither can be tried here, the user has to test Win+V and the phone.

## Next step
Decide with the user whether the first release waits for it; if not, it is the first task after the release.
