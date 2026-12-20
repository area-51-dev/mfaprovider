# ADR-0050: One Android signing key for GitHub and Google Play (our own, uploaded as the app signing key)

- Status: accepted
- Date: 2026-12-21
- Related tasks: TASK-0066

## Context
The app is published as a signed APK on GitHub Releases and, later, on Google Play. Android updates an installed app only from a package with the same signature. Play App Signing, by default, signs what Play delivers with a key Google makes and never gives out, so a GitHub APK (our key) and a Play install (Google's key) cannot update each other. Play also takes only Android App Bundles (AAB) for a new app.

## Options considered
1. **Google's key for Play, our key for GitHub.** Simplest and lowest key risk. Two separate channels that cannot update each other.
2. **Our own key as the Play app signing key** (exported with Google's PEPK tool and uploaded). One signature everywhere, fully automated builds. We keep the key for good.
3. **Google's key everywhere:** download the Google-signed universal APK from Play Console for each release and attach it to GitHub. One signature, but manual, Play must accept the build first, and we depend on Google's account standing.

## Decision
Option 2 (user, 2026-12-21). The key is made by `scripts/make-android-key.ps1`, kept offline by the user, and its secrets are in GitHub Actions. The same key signs the GitHub APK and the AAB for Play, and is uploaded to Play App Signing before the first release. The release workflow builds the APK and the AAB together. A separate Play upload key (optional in the console) is not used for now. The key is only ever given to a `sign` job that runs `apksigner` and `jarsigner` and nothing else, through the secrets of a GitHub Environment `release` that only `main` and `v*` tags can use; the jobs that build the app never see it (TASK-0071, review findings F-24 and F-25).

## Consequences
+ A GitHub install and a Play install update each other; the release job stays automatic.
- Losing the key, or its password, means installed copies can never be updated, and Play cannot reset it for us. The offline backup is not optional.
- A leak of the key lets anyone sign updates that Android accepts. It exists only in the user's backup and as a GitHub secret available to the release job.
- The choice is made at the Play Console before the first release and is hard to undo; the first Google-made key had no installs (0%) when it was replaced.
- `pnpm tauri android build --apk --aab` has not run in CI yet; the dry run shows whether the AAB path is right.
