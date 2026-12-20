# ADR-0047: One app identifier on every platform

- Status: accepted
- Date: 2026-12-20
- Related tasks: TASK-0068
- Supersedes: ADR-0015, ADR-0046

## Context
Tauri accepts letters, digits, hyphens and periods in the identifier; Android accepts letters, digits, underscores and periods in a package name. ADR-0015 kept the user's `dev.area_51.android.mfaprovider` as the Android `applicationId` next to a different code namespace, and ADR-0046 gave desktop release builds a third identifier. Three spellings of one app, two override files, and release and development builds on desktop with separate data folders. Nothing has been published, so no store listing is tied to any of them.

## Options considered
1. Keep the three spellings (status quo).
2. One identifier made of the characters both platforms accept: `dev.area51.mfaprovider`.

## Decision
Option 2. `identifier` in `tauri.conf.json`, the Android `namespace` and the Android `applicationId` are all `dev.area51.mfaprovider`. The platform override files are removed. Debug Android builds keep the `.debug` suffix on the application id so they install next to a release.

## Consequences
- One id for signing, stores, the desktop installers and the desktop data folder; development and release builds on a PC share one vault folder.
- The id is permanent once the app is on Google Play.
- Installs of the old ids (debug phone build, dev vault folder) are orphaned and start empty.
