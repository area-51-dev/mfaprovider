# TASK-0084: The app freezes for 5–10 seconds on the initial load

- Status: open (not started; the user asked to find out why later)
- Created: 2026-12-25
- Updated: 2026-12-25
- Related ADRs: none yet

## Goal
The user reported (2026-12-25, while setting up the phone test): sometimes the initial load of codes and folders takes 5–10 seconds, and during that time the app freezes — no menus open, no refresh. It should stay usable (or show a clear loading state) instead of freezing.

## Acceptance criteria
- [ ] The cause is found (which work runs on which thread during the first load: vault read/decrypt, list fetch, look-alikes lookup, code generation).
- [ ] The UI stays responsive during the initial load, or shows an explicit loading state that does not block the menus.
- [ ] Tests cover the fix; typecheck, lint and the suites pass.

## Decisions & notes (append-only, dated)
- 2026-12-25: Created from the user's report. Not investigated yet — the user said "we need to find out why later". Suspects to look at first: whether the first `list_entries`/`look_alikes`/codes round runs while the vault is still decrypting (Argon2 on the phone is slow by design), and whether any of the IPC work runs on the main thread; the freeze covering the menus suggests a blocked main thread or a synchronous frontend wait, not just slow data.

## Next step
Reproduce (phone and desktop), profile which call blocks, then decide the fix.