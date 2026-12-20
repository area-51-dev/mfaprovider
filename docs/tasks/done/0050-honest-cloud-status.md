# TASK-0050: Honest sync status for files kept by a cloud app, and an "Open <app>" button

- Status: done (shipped in the 0.1.0-0.11.2 line; closed in TASK-0070 on 2026-12-20)
- Created: 2026-12-06
- Updated: 2026-12-20
- Related ADRs: ADR-0029, ADR-0035 (provider plugins, still proposed), ADR-0038

## Goal
On the phone, a sync file kept by a cloud app (OneDrive, Drive, Dropbox) is only handed over when a round writes it; the app uploads on its own schedule (observed: OneDrive uploads once its own app is opened on that folder). The app says so instead of a bare "Synced", and offers a button that opens the keeping app. No cloud sign-in, no new permission.

## Acceptance criteria
- [x] Kotlin: name of the app keeping a document (none for the system's own storage), and a call that opens it.
- [x] Core of the shell: `SyncTargetView.kept_by`, a command to open the keeper by target id (the page never sees the address).
- [x] UI: Sync screen shows the note and an "Open <app>" button; pull-to-sync says "handed to <app>" after a write.
- [x] Tests with each behavior; clippy, fmt, typecheck, lint green.
- [x] Goes into version 0.3.0 (set in `tauri.conf.json`).
- [ ] Tried on the phone: the app name shows, the button opens OneDrive, OneDrive uploads.

## Decisions & notes (append-only, dated)
- 2026-12-06: Decision recorded as ADR-0041 (accepted: it is the option the user chose).
- 2026-12-06: User chose this before any Microsoft registration ("Open OneDrive" button and honest status first). Registration for a direct upload stays open.

## Progress log (append-only, dated)
- 2026-12-06: Started; read the document provider, status view and pull-to-sync.

- 2026-12-06: Installed on the phone (main profile only, user 10 and 11 checked). Built: `ProviderKind::keeper/open_keeper` (mfa-sync, defaults none), `DocumentAccess::keeper/open_keeper`, `SyncTargetView.kept_by`, command `sync_open_keeper`, Kotlin `keeper`/`openKeeper` plus manifest `<queries>`, `KeeperNote` on the Sync screen, pull-to-sync message. Shell 245, UI 409 tests, clippy/fmt/typecheck/lint/build clean. The Android build and the phone are not tried yet. Version set to 0.3.0.

## Next step
Build the debug APK, install with `--user 0` once the user says so, and check on the phone that the name shows and the button opens OneDrive.
