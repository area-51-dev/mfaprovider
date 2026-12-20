# TASK-0059: Change the sync password

- Status: in-progress
- Created: 2026-12-15
- Updated: 2026-12-15
- Related ADRs: ADR-0018 (change sync password: same master key and secret, locked with the new password), ADR-0019 (the lock is watched after a change), ADR-0020 (device password before changing sync)

## Goal
The person who has lost the sync password of a sync can set a new one from any device that has joined that sync, without knowing the old one. The device already holds the master key and the sync secret in its encrypted vault, so the file's lock is simply made again with the new password. Other joined devices carry on; a new device joins with the new password.

## Acceptance criteria
- [x] Core: `change_sync_password` and `change_password_round` already exist and are tested (TASK-0017).
- [x] Core: the history notes "Changed the sync password of NAME" when the new lock was written.
- [x] Shell: command `sync_change_password(target, device_password, new_password)` runs a round that locks the file with the new password; refuses a wrong device password and a short or weak new password; tests.
- [x] UI: on each sync card **Change sync password…** asks for the new password twice (with the strength meter), then the device password, says it takes a few seconds, and says what happened; tests.
- [x] Docs: `docs/sync.md` says it exists and what it does and does not protect against (a leaked file with the old password still opens old copies in the cloud's history: ADR-0018).
- [x] `scripts/check.sh` green (see log); version 0.8.0.
- [ ] Seen on the PC and the phone: change it, then join a second device with the new password.

## Decisions & notes (append-only, dated)
- 2026-12-15: The user cannot find the password of their first sync. A device that has joined needs no old password: ADR-0018 already says "the same MK and secret are locked with the new password". No new ADR: the decision exists; this task only builds the missing app part.
- 2026-12-15: Not a substitute for a new master key. If the old password leaked together with the file, old versions kept by the cloud still open with it; that case is "Create a new master key" (not built).

## Progress log (append-only, dated)
- 2026-12-15: Started. Found core and `mfa-sync::change_password_round` done and tested; the shell command and the screen are missing.

- 2026-12-15: Built. Core: `record_upload` notes "Changed the sync password of NAME" (core 386 tests). Shell: `sync_service::sync_change_password` (a round whose merge step calls `change_sync_password`, a refused change is not noted as a failed sync) and command `sync_change_password`, 6 tests (shell 275). UI: `ChangeSyncPassword` on the target card (new password twice with strength meter, then device password), `NewSyncPasswordForm` takes labels, intro and Cancel; 4 tests. docs/sync.md updated. `scripts/check.sh` passes. Version 0.8.0 (0.7.0 was the unlock fix, TASK-0058, not yet committed).

## Next step
The user tries it on the PC (Sync screen, the card of the sync whose password was lost), then joins or re-joins a device with the new password; then commit (TASK-0058 and 0059 together or apart, as the user prefers).
