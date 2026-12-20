# TASK-0054: OneDrive that can be trusted: conflict copies, and a direct upload

- Status: open
- Created: 2026-12-08
- Updated: 2026-12-08
- Related ADRs: ADR-0029, ADR-0034, ADR-0041 (names the keeping app); a new ADR is needed before building

## Goal
A sync file on OneDrive either reaches the other devices, or the app says why not. Two parts: (1) notice when OneDrive has split the file into a conflict copy; (2) decide whether the app talks to OneDrive itself (Microsoft Graph, app folder) so an upload can be confirmed.

## Acceptance criteria
- [ ] Which file the PC's sync really reads is confirmed in the Sync screen (user).
- [ ] Decision on a direct Graph upload (needs the user's Azure app registration) recorded as an ADR.
- [ ] Conflict copies next to a sync file (`name 1.mfasync`) are detected and reported; tests.
- [ ] If Graph is chosen: sign-in, upload with eTag check, confirmed status; tests.

## Decisions & notes (append-only, dated)
- 2026-12-08: Finding. The PC's OneDrive folder holds two sync files with the same plaintext header (same sync): `mfa-provider.mfasync` (2026-12-06 23:33, 15529 bytes) and `mfa-provider 1.mfasync` (2026-12-07 01:14, 12457 bytes). A name with " 1" is how OneDrive keeps a second copy when two devices changed one file before it synced. The newer copy is smaller, which fits the phone having moved a folder out. Not confirmed: the bodies are encrypted and were not opened. The sync file on the phone cannot be read over adb (OneDrive keeps it in its private storage; its logs do not name files).
- 2026-12-08: The app only reads the file name it was given, so a conflict copy is invisible to it. This would explain the moved folder still showing on the PC.

- 2026-12-08: User reports they deleted the old file and renamed the "1" copy to the real name, and the sync then seemed to work, but could not confirm what the sync did. That is the reason for TASK-0055 (activity history). Confirms the conflict-copy cause as likely, not proven.

## Progress log (append-only, dated)
- 2026-12-08: Looked at the PC folder and the phone's OneDrive storage and logs. Nothing was changed.

## Next step
User: in the PC app's Sync screen, read which file each sync points to and its status line. Then decide on the Azure registration; if yes, write the ADR.

- 2026-12-20: The user registered the Azure app (public client, personal and work accounts). Application (client) ID `2147c949-bf63-4cc8-8516-ab7aa4e040c8` (not a secret). Delegated permissions granted in the registration: Files.ReadWrite.AppFolder, Files.ReadWrite.Selected, offline_access, User.Read. Only AppFolder and offline_access are needed; Selected and User.Read can go. Redirect URIs (desktop: loopback; Android: msauth with the signing hash) are still to be added. Next: the ADR for a direct Graph upload.
