# TASK-0068: One app identifier on every platform

- Status: done
- Created: 2026-12-20
- Updated: 2026-12-20
- Related ADRs: ADR-0047 (supersedes ADR-0015 and ADR-0046)

## Goal
The app is called `dev.area51.mfaprovider` on Android, Windows and Linux: one `identifier` in `tauri.conf.json`, one Android `applicationId` and `namespace`, no platform override files. Done when check.sh is green, the Android debug APK installs and runs under the new id, and a release dry run passes.

## Acceptance criteria
- [x] ADR-0047 written, ADR-0015 and ADR-0046 marked superseded, index updated
- [x] `tauri.android.conf.json` and `tauri.desktop-release.conf.json` removed; release workflow no longer passes `--config`
- [x] Kotlin sources moved to `dev/area51/mfaprovider`; package names, JNI/plugin constants, proguard rules, build.gradle.kts updated
- [x] Docs updated (android.md, release.md, app/README.md)
- [x] scripts/check.sh green; Android build installs
- [x] Dry run green

## Decisions & notes (append-only, dated)
- 2026-12-20: The user chose `dev.area51.mfaprovider` (their site is area-51.dev; underscore is not allowed by Tauri, hyphen not by Android, so only letters, digits and periods are common to both). The `android` segment is dropped: the id no longer separates products by platform. Nothing is published yet, so no store history is lost. The watch face keeps its own id.
- 2026-12-20: Cost to the developer: the old debug install (`dev.area_51.android.mfaprovider.debug`) and the old desktop dev vault folder are left behind; the new id starts empty and joins the sync again.

## Progress log (append-only, dated)
- 2026-12-20: Task created.
- 2026-12-20: Renamed everywhere; check.sh green; debug APK installed on the Pixel as dev.area51.mfaprovider.debug (0.11.1) and started. The old dev.area_51 debug app is still on the phone for the user to remove.

## Next step
Commit and push, check CI, run the release dry run; then move this task to done/. No version bump (no new feature).
- 2026-12-20: CI green on f71108e; dry run 50638998924 green (all package jobs). Done; no version bump.
