# TASK-0093: Secrets and connections left exposed: sync secret, lock on sleep, icon fetch

- Status: in-progress
- Created: 2027-01-02
- Updated: 2027-01-02
- Related ADRs: ADR-0057
- Findings: TASK-0091

## Goal
The sync secret hides after a minute, the vault locks when the computer sleeps or the screen locks, and the icon fetch keeps its address guard (F9, F5, F4).

## Acceptance criteria
- [x] `ShowSyncSecret` hides after 60 s while the Sync screen keeps refreshing (test with re-renders)
- [x] The icon fetch ignores system and environment proxies (test with a proxy variable set)
- [ ] Windows: sleep and session lock send `SystemEvent::Suspended`; tried by the user
- [x] Linux: done the same way, or the threat model says it is missing
- [x] Threat model updated

## Decisions & notes (append-only, dated)
- 2027-01-02: Planned from the TASK-0091 review. Own minor version when finished.

## Plan
1. `ShowSyncSecret.tsx`: keep `onClose` in a ref so the timer depends only on `shown`.
2. `ipc/favicon.rs` `get_pinned`: add `.no_proxy()`. Users who only reach the web through a proxy
   can then no longer fetch icons; upload still works.
3. Windows: session-lock and power notifications in the shell (needs `unsafe` Win32 calls, so keep
   them in one small module). Linux: logind over D-Bus is a new dependency; decide in an ADR first.

## Progress log (append-only, dated)
- 2027-01-02: Task created with the plan; no code changed.
- 2027-01-02: Timer fixed with a test. `.no_proxy()` added; no test yet (it needs a proxy variable set in a
  separate process).
- 2027-01-02: Proxy guard tested in a second process; the test fails without it.
- 2027-01-02: Windows lock on suspend and session lock built (`power.rs`), in 0.18.0; not tried
  by hand. Linux is recorded as missing in the threat model.

## Next step
The user tries Win+L and sleep.
