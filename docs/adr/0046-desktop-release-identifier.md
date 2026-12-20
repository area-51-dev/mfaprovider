# ADR-0046: Desktop release builds use a valid bundle identifier

- Status: superseded by ADR-0047
- Date: 2026-12-20
- Related tasks: TASK-0066
- Related ADRs: ADR-0015 (Android application id keeps the underscore; the code namespace does not)

## Context
ADR-0015 kept `dev.area_51.android.mfaprovider` as the desktop `identifier` so that the desktop app-data folder, named after the identifier, stays where it is. That was enough for `tauri dev`. The first release dry run (2026-12-20) showed that `tauri build` refuses it for every desktop bundle (NSIS, MSI, deb, AppImage, rpm): the bundle identifier may only contain letters, digits, hyphens and periods.

## Options considered
1. **Change the identifier for every desktop build** and move the existing data folder once. One identity everywhere; but a migration of the vault folder (code that runs once for the people who ran development builds), and it touches the vault's location.
2. **Override the identifier for release builds only** (this ADR). Development builds keep the old identifier and their folder; release builds use a valid one and their own folder.
3. Rename the id for everyone (including Android): rejected in ADR-0015.

## Decision
Option 2. `app/src-tauri/tauri.desktop-release.conf.json` sets `identifier` to `dev.area-51.mfaprovider`; the release workflow passes it with `--config` to every desktop `tauri build`. Android is untouched.

## Consequences
- A released desktop app keeps its data in the folder named `dev.area-51.mfaprovider` (and stays there for good: this name is now part of the release's identity).
- A machine that runs both a development build and a release build has two separate vaults. For the developer that means a release installed next to the dev build starts empty and joins the sync again with the secret and the sync password. This also keeps development data out of reach of an installed release.
- Switching to one identifier later (option 1) stays possible, with a migration.
