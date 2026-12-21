# TASK-0078: Encrypted export (accounts, folders, optionally sync information)

- Status: in-progress
- Created: 2026-12-21
- Updated: 2026-12-21
- Related ADRs: ADR-0011 (vault format), ADR-0018 (sync keys and secrets); a new ADR is needed for the export format

## Goal
A person can export their vault to one encrypted file and import it into another copy of the app, on the same kind of device or another. This is the way to move between two apps that keep separate vaults (for example a debug and a release build, or an old and a new phone) without any app-to-app channel that would hand out seeds. It also serves as a backup. There is no export today; import exists (`mfa-formats`).

## Scope
- **Always:** accounts (with their seeds, notes, icons, tags) in an encrypted file protected by a password chosen at export time (Argon2id plus XChaCha20-Poly1305, as for the vault; password strength check as for the device password).
- **Optional, on by default:** the folder structure (folders, colours, icons, parents, which account sits where).
- **Optional, off by default:** the sync information, so that a copy of the app can carry on syncing with the same file: sync names and ids, master key, sync secret. This is as sensitive as the seeds; the export dialog must say so.
  - Phone to phone and PC to PC should work without further steps where the sync file's location still means something.
  - Between phone and PC the location (a path or an Android document address) will not be valid; the import keeps the sync and asks the person to pick the file again.
- **Not exported:** the device password, the biometric wrapping, the history (decide: optional?).
- **Plaintext export** stays a separate, explicitly confirmed option (CLAUDE.md), not the default.

## Acceptance criteria
- [ ] ADR for the export format (versioned, authenticated header, bounded sizes, unknown fields preserved) and its threat notes.
- [ ] Core: write and read the format; round trip tests for accounts, folders, sync information; wrong password and damaged file are refused without a partial import.
- [ ] Import into an existing vault merges with a preview (as the sync join does) and into an empty vault restores.
- [ ] UI: export dialog with the three choices and the warning; import accepts the file and the mapping of folders.
- [ ] No secret or password in logs, errors or the clipboard; the written file has no more rights than the vault file; the save location is chosen by the person.
- [ ] Sync information imported from another platform leaves the sync turned on but needing a new location, and says so.
- [ ] User docs (site: Accounts and Help pages) and the threat model updated.

## Decisions & notes (append-only, dated)
- 2026-12-21: Asked for by the user while thinking about migration between two apps with different vaults. A direct app-to-app transfer was rejected: Android keeps app data private, a seed-handing channel would be a malware target, and debug and release builds are signed with different keys, so signature-based protection would not apply.

## Progress log (append-only, dated)
- 2026-12-21: Task created. No work started.

## Next step
Session and IPC commands (export asks the device password again; import of an export through the existing preview, creating folders by name), then the UI (Export in the menu, Import accepts .mfaexport), then docs and threat model; accept ADR-0052.
- 2026-12-21: ADR-0052 written (proposed): the export is a vault file sealed with a password chosen at export, marker in the payload extras; phase 1 = accounts + optional folders. Core done: `vault/export.rs` (`write_export`, `read_export`, 7 tests incl. no device state, no seed in the file, vault file refused). The user wants this before the release; release waits.
