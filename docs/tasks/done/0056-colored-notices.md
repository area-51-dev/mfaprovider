# TASK-0056: Colored, bordered notices for every message

- Status: done (shipped in the 0.1.0-0.11.2 line; closed in TASK-0070 on 2026-12-20)
- Created: 2026-12-09
- Updated: 2026-12-20
- Related ADRs: ADR-0044

## Goal
Every message the app shows (errors, warnings, info, success such as "Code copied") uses one `Notice` component with a tone, so messages are easy to tell apart and to notice.

## Acceptance criteria
- [x] `Notice` component with four tones, icon, compact variant; tokens for light and dark; tests.
- [x] Every `role="alert"` / `role="status"` message in the UI uses it.
- [x] Existing tests green; typecheck, lint, build clean.
- [x] Version 0.6.0.
- [ ] Seen in the real window (light and dark).

## Decisions & notes (append-only, dated)
- 2026-12-09: User asked for color and a border on warnings and infos ("code copied" is not clear), and said to convert everything.

## Progress log (append-only, dated)
- 2026-12-09: Started; ADR-0044 written.

- 2026-12-09: Built `components/notice.tsx` (4 tones, icon, compact, light/dark tokens in index.css, 7 tests). Migrated all error messages (18 files), the duplicate warning (now an alert), info/success messages (import, camera, change password, sync report, sync notice), the transient list message (compact success pill in a reserved line), and the two delete confirmations (error tone). EntryForm duplicate tests now look for role alert. UI 444 tests, typecheck, build clean; version 0.6.0.

## Next step
The user looks at light and dark mode in the PC window; then commit.
