# Releasing

A release is built by `.github/workflows/release.yml` from a tag. Nothing is published until you publish the draft.

## One-time setup: the Android signing key
Done by the person who owns the app, once, and the key is kept offline. **If this key is lost, installed copies cannot be updated** (Google Play can keep a copy of the key for you when you enrol in Play App Signing).

1. Make the key (needs a JDK; Android Studio's `jbr` has `keytool`):
   `keytool -genkeypair -v -keystore release.jks -alias mfa-provider -keyalg RSA -keysize 4096 -validity 10000`
   Choose a long store password; use the same for the key if asked.
2. Keep `release.jks` and the passwords in your password manager and on an offline backup. Never commit them.
3. In the GitHub repository: **Settings, Secrets and variables, Actions**, add four secrets:
   - `ANDROID_KEYSTORE_BASE64`: the file as base64 (`base64 -w0 release.jks`; on Windows PowerShell `[Convert]::ToBase64String([IO.File]::ReadAllBytes("release.jks"))`)
   - `ANDROID_KEYSTORE_PASSWORD`, `ANDROID_KEY_ALIAS` (`mfa-provider`), `ANDROID_KEY_PASSWORD`
   Only the release job can read them; they are not available to pull requests.

## Each release
1. All tasks of the release are done; `scripts/check.sh` is green; CI on `main` is green.
2. Set the version in `app/src-tauri/tauri.conf.json` and add its section to `CHANGELOG.md` (`## [x.y.z] - date`). The workflow refuses a tag that does not match both.
3. Dry run (publishes nothing): **Actions, Release, Run workflow** on `main`. Download the artifacts and try them: the Windows installer on a clean machine, the `.deb` or AppImage on Ubuntu, the `.rpm` (already installed and started by the workflow), the APK on a phone.
4. Tag and push: `git tag vX.Y.Z && git push origin vX.Y.Z`. The workflow builds everything again and creates a **draft** release with the installers, the APK and `SHA256SUMS.txt`, and the changelog section as its notes.
5. Read the draft, then publish it on GitHub.

## Data folder of desktop releases
Desktop release builds use the identifier `dev.area-51.mfaprovider` (ADR-0046), so an installed release has its own vault folder, separate from development builds. A developer who installs a release joins the sync again.

## Not signed yet
Windows installers are unsigned, so SmartScreen warns; the release notes say so. Signing needs a code-signing certificate, a cost decision made later.
