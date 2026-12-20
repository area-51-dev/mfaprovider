# TASK-0067: Camera scan: the permission question must not lock the app, and a stuck start must say so

- Status: in-progress
- Created: 2026-12-20
- Updated: 2026-12-20
- Related ADRs: ADR-0017 (system screens do not lock), ADR-0028

## Goal
On the phone the first "Scan with the camera" showed the system's permission question; the app lost focus, locked, and the next visit to "Scan code" stayed at "Starting the camera…" for ever. The permission question must not lock the app, and a camera that does not start must say so and offer another try.

## Acceptance criteria
- [x] Before the first camera request the page asks for the system-screen excuse (`expectSystemScreen`), unless the camera is already allowed; tests.
- [x] After 20 s without a camera the screen says it has not started, tells the user to answer a system question if one is open, and offers **Try again**; the first request is not given up; tests.
- [ ] Seen on the phone: the first scan with the permission question no longer locks; a scan after a lock works. (The second visit's hang was not reproduced here: the logs did not show the cause; the recovery path is the fix.)
- [ ] `scripts/check.sh` green; CI green.

## Decisions & notes (append-only, dated)
- 2026-12-20: The excuse (`PickerExcuse`) is good for one departure and two minutes, so asking for it only when the camera is not yet allowed keeps it from lingering on every scan. A WebView that cannot answer `navigator.permissions.query` is treated as "not allowed yet".
- 2026-12-20: Cause of the lock: the camera step, unlike every other screen that leaves for a system dialog, never asked for the excuse. Cause of the permanent "Starting the camera…" is not established.

## Progress log (append-only, dated)
- 2026-12-20: Created after the user's report; fix and tests written (camera tests 11 pass).

## Next step
Run scripts/check.sh, commit, build 0.11.1 or later for the phone and ask the user to repeat the scan with a fresh permission.
