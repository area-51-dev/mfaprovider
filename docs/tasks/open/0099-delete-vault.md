# TASK-0099: Delete the vault on this device, leaving sync files alone

- Status: in-progress
- Created: 2027-01-02
- Updated: 2027-01-02
- Version: 0.19.0
- Related ADRs: ADR-0063

## Goal
The user: "create a "delete vault" option that would wipe the local vault but woukdn't touch the syncs".

## Acceptance criteria
- [x] Settings has "Delete vault", which asks for the device password
- [x] Before that it says how many accounts are only on this device, and that sync secrets go too
- [x] The vault file, its old copies and the biometric unlock are removed; no sync file is changed
- [x] The app then offers to create a new vault
- [ ] Tried by the user

## Decisions & notes (append-only, dated)
- 2027-01-02: Needs an unlocked vault and its password. Someone who forgot the password cannot use it.

## Progress log (append-only, dated)
- 2027-01-02: Task created.
- 2027-01-02: Built with tests, in 0.19.0. Not tried by hand.

## Next step
The user tries it on a vault they can spare.
