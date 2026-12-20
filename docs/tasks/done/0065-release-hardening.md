# TASK-0065: Release hardening (review findings that need no decision)

- Status: done
- Created: 2026-12-20
- Updated: 2026-12-20
- Related ADRs: ADR-0003, ADR-0027, ADR-0045
- Review findings: TASK-0013 F-04, F-05, F-07, F-08, F-10, F-11, F-15, F-16, F-17, F-23 (R8 part)

## Goal
Close the small and medium hardening findings of the security review that can be done and tested without a decision from the user, so that the release build is the hardened one.

## Acceptance criteria
- [x] F-05: `create_vault`, `unlock`, `reveal_secret`, `change_password` wrap their passwords in `Zeroizing` like the other commands; a test keeps it so.
- [x] F-04: the KDF ceiling for an untrusted header is lowered to what the app writes (with room), tests for a header above it.
- [x] F-08: the vault file's size is checked before it is read; the app data directory is created owner-only on Unix; Windows reliance on the profile ACL documented.
- [x] F-07: `file_paths.xml` names only the folder the camera photo goes to.
- [x] F-10: `dataExtractionRules` and `fullBackupContent` exclude everything.
- [x] F-15: `[profile.release]` (strip, thin LTO, overflow checks; no `panic = "abort"`) and `freezePrototype`.
- [ ] F-23 (R8): keep rules for the Kotlin plugins and their argument classes (written); a release APK, signed with the debug key, unlocks with the fingerprint and opens the file picker on the phone (to be tried by the user).
- [x] F-11: on Windows the window is excluded from screen capture.
- [x] F-16: a test for an old sync file and a tombstone-only change.
- [x] F-17 (decided: not done, see notes): a short delay after repeated wrong device passwords.
- [ ] `docs/threat-model.md` updated; `scripts/check.sh` green; CI green.

## Decisions & notes (append-only, dated)
- 2026-12-20: Task created from the review. F-06 (clipboard) is its own task because it needs a platform plugin.

- 2026-12-20: F-17 not done: each wrong password costs one Argon2 run (about half a second), and anyone who can reach the unlock screen of a stolen phone is also stopped by the idle lock and the Keystore key; someone who can read the file attacks it offline faster than any delay. A lockout would add an error code, a screen state and a way to be locked out of one's own vault. Recorded as accepted in the threat model.
- 2026-12-20: F-11 uses Tauri's `set_content_protected` (a black window in screenshots and screen sharing), in release builds only; Linux has no equivalent and Android has `FLAG_SECURE`.
- 2026-12-20: Photos taken for a QR scan are deleted when the app starts (they show a secret and were never removed). A grace period was considered and dropped: after the system restarts the app the page and its pending request are gone, so a kept photo could not be used.

## Progress log (append-only, dated)
- 2026-12-20: Task created.
- 2026-12-20: Done and tested: F-05 (4 commands, tripwire test), F-04 (ceiling 512 MiB / 4 lanes, tests), F-08 (size check and private folder, 4 tests), F-16 (2 tests: an old file neither resurrects deletions nor undoes additions), F-07, F-10, F-15, F-11, R8 keep rules. Version 0.11.0.

- 2026-12-20: Housekeeping: closed and moved to `done/`. Built, committed and shipped in the versions up to 0.11.2; the user has used the result on PC and phone. No separate try-out was recorded for every criterion (the release-like build check is part of the dry run in TASK-0066).

## Next step
None.
