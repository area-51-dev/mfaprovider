# TASK-0069: Per-sync names in password managers, and a pairing QR

- Status: open
- Created: 2026-12-20
- Updated: 2026-12-20
- Related ADRs: ADR-0021 (names in password managers), ADR-0018 (sync keys); a new ADR is needed

## Goal
Each sync file has its own "name in password manager" for its sync secret and sync password, the same on every device that joins it, so that two syncs no longer overwrite each other's entries. Second part: a way to carry a sync to another device by QR code.

## Acceptance criteria
- [ ] Decision on where the name lives (see notes) recorded as an ADR
- [ ] Naming a sync when it is created; the name shows in "Name in password managers" on every sync screen and on join
- [ ] Files made before this change still work (fallback name)
- [ ] Decision on the QR content recorded; implemented if accepted

## Decisions & notes (append-only, dated)
- 2026-12-20: User request. Today both names are fixed (`SYNC_SECRET_NAME`, `SYNC_PASSWORD_NAME`, ADR-0021), so a second sync overwrites the first one's entries in a manager.
- 2026-12-20: The name has to be known to a joining device before it can decrypt anything, so it has to come from the readable header (125 bytes, fixed layout, `sync_file.rs`) or be derived from the sync id, which the header already holds. A name in the header is a file-format change and is visible to anyone who holds the file.
- 2026-12-20: A joined device keeps the master key and sync secret, not the sync password. So a QR from a joined device can carry the secret (it already does, `qr_svg` in the recovery sheet), but not the password unless the user types it there. Carrying the master key instead would let a new device skip the password: a different trust model, own ADR.
- 2026-12-20: Android already sets FLAG_SECURE (no screenshots of a QR).

## Progress log (append-only, dated)
- 2026-12-20: Task created; options put to the user.

## Next step
Wait for the user's choice of where the name lives and of the QR content, then write the ADR.
