# TASK-0069: Per-sync names in password managers, and a pairing QR

- Status: in-progress
- Created: 2026-12-20
- Updated: 2026-12-20
- Related ADRs: ADR-0021 (names in password managers), ADR-0018 (sync keys), ADR-0048 (name in the file)

## Goal
Each sync file has its own "name in password manager" for its sync secret and sync password, the same on every device that joins it, so that two syncs no longer overwrite each other's entries. Second part: a way to carry a sync to another device by QR code.

## Acceptance criteria
- [ ] Core: sync file format version 2 with the name; version 1 files still read; spec updated
- [ ] Core: names unique per device; rename writes the file; other devices adopt it and report it; clash reported
- [ ] Shell: name on turn-on, name of a chosen file, rename command
- [ ] UI: name asked on turn-on; credential names per sync everywhere; rename; notices for changed/clashing names
- [ ] Secret-only QR: scan it when joining; "Copy secret" button using the clipboard helper
- [ ] check.sh green; tried on phone and PC

## Decisions & notes (append-only, dated)
- 2026-12-20: User request. Today both names are fixed (`SYNC_SECRET_NAME`, `SYNC_PASSWORD_NAME`, ADR-0021), so a second sync overwrites the first one's entries in a manager.
- 2026-12-20: The name has to be known to a joining device before it can decrypt anything, so it has to come from the readable header (125 bytes, fixed layout, `sync_file.rs`) or be derived from the sync id, which the header already holds. A name in the header is a file-format change and is visible to anyone who holds the file.
- 2026-12-20: A joined device keeps the master key and sync secret, not the sync password. So a QR from a joined device can carry the secret (it already does, `qr_svg` in the recovery sheet), but not the password unless the user types it there. Carrying the master key instead would let a new device skip the password: a different trust model, own ADR.
- 2026-12-20: Android already sets FLAG_SECURE (no screenshots of a QR).

- 2026-12-20: User chose option A (name in the file header), unique names per device, renames propagate with an info/warning on other devices, and the secret-only QR plus a copy-secret button. See ADR-0048. The pairing QR (master key) is not built.

## Progress log (append-only, dated)
- 2026-12-20: Task created; options put to the user.

- 2026-12-20: Goes into version 0.11.2 (the user chose to stay on 0.11.x until the security review is finished).
- 2026-12-20: Done and tested in core (408 tests), shell (289) and UI. Format version 2 with the name; rename writes the file (no password needed: the slot is untouched, lock id and AAD of the wrapped key use the version-1 form); other devices adopt a rename and report it; clash reported and own name kept; join refused if the name is taken; old (version 1) files get the writing device's name. Secret QR scan through a new `sync_secret_from_image` command and a generic `CameraScanner`; copy-secret button. Not yet tried on phone/PC with a real password manager.

## Next step
Run scripts/check.sh, commit and push; then the user tries it on the phone and PC (rename, join with scan, password manager names). The existing syncs are version 1 files: the first sync after the update upgrades them to version 2 with the local name.
