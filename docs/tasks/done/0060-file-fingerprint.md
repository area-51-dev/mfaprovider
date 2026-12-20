# TASK-0060: A fingerprint of the sync file, to see whether two devices have the same one

- Status: done
- Created: 2026-12-15
- Updated: 2026-12-20
- Related ADRs: ADR-0018, ADR-0019 (the lock is told apart by the hash of the header)

## Goal
After the sync password was changed on one device, a new device could not use it. Whether it sees the new file, an old copy or another file cannot be told from the message "wrong password or secret, or damaged". A short, non-secret fingerprint of the file's header, shown on both devices, settles it.

## Acceptance criteria
- [x] Core: `file_fingerprint(file)` gives eight hex characters (as `AB12-CD34`) of the header's SHA-256 (the lock id), the same for the same lock, different after a password change; refuses what is not a sync file; tests.
- [x] Shell: `sync_file_fingerprint(target)` reads the target's file and `sync_chosen_fingerprint()` reads the file chosen for joining; each returns the fingerprint and the size in bytes; the service is not held during the read; tests.
- [x] UI: each sync card has **Show file fingerprint**; a failed join shows the fingerprint and size of the file the device sees, and says how to compare; tests.
- [x] Docs: `docs/sync.md`.
- [x] `scripts/check.sh` green; version 0.9.0.
- [ ] Seen on the PC and on the phone.

## Decisions & notes (append-only, dated)
- 2026-12-15: The fingerprint is the first four bytes of the lock id (SHA-256 of the 125-byte header). The header holds the salt, nonce and wrapped key, which are not secret (the file's header is readable without the password), so showing a hash of it reveals nothing. Eight hex characters (32 bits) is enough to tell two files apart by eye; it is not a security check.
- 2026-12-15: No new ADR: no new design decision, a diagnostic only.

## Progress log (append-only, dated)
- 2026-12-15: Started.

- 2026-12-15: Built. Core `file_fingerprint` (4 tests, core 390). Shell `sync_file_fingerprint(target)` and `sync_chosen_fingerprint()` read the file with the service released, `FileFingerprintView` (5 tests, shell 280). UI `FileFingerprint` on each card and the fingerprint of the seen file after a failed join (4 tests). docs/sync.md. `scripts/check.sh` passes. Version 0.9.0.

- 2026-12-20: Housekeeping: closed and moved to `done/`. Built, committed and shipped in the versions up to 0.11.2; the user has used the result on PC and phone. No separate try-out was recorded for every criterion.

## Next step
None.
