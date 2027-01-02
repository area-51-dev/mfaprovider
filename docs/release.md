# Releasing

A release is built by `.github/workflows/release.yml` from a tag. Nothing is published until you publish the draft.

## One-time setup: the Android signing key
Done by the person who owns the app, once, and the key is kept offline. **If this key is lost, installed copies cannot be updated** (Google Play can keep a copy of the key for you when you enrol in Play App Signing).

1. Make the key: run `powershell -ExecutionPolicy Bypass -File scripts\make-android-key.ps1` (it finds Android Studio's `keytool`, asks for the password itself, writes the key outside the repository, copies the base64 text for the secret to your clipboard). By hand instead:
   `keytool -genkeypair -v -keystore release.jks -alias mfa-provider -keyalg RSA -keysize 4096 -validity 10000`
   One password only: a PKCS12 key store has no separate key password (Java ignores one), so a second password adds nothing. keytool's "keystore password" and "key password" prompts, the two GitHub secrets and the two pepk prompts all take that same password.
2. Keep `release.jks` and the passwords in your password manager and on an offline backup. Never commit them.
3. Make the GitHub **Environment** that holds the key (ADR-0050, TASK-0071). In the repository: **Settings, Environments, New environment**, name it exactly `release`, then:
   - **Deployment branches and tags:** *Selected branches and tags*, add the branch rule `main` and the tag rule `v*`. A run from any other branch gets no secrets.
   - **Required reviewers** (optional): add yourself, so that every signing run waits for your approval. If GitHub will not take your name (reviewers need a public repository, or a paid plan for a private one), skip it: the branch and tag rules are what protect the key.
   - **Environment secrets** (not repository secrets: only a job that names the environment can read these, and only the `sign` job does):
     - `ANDROID_KEYSTORE_BASE64`: the file as base64 (the key script puts it on your clipboard; by hand on Windows PowerShell `[Convert]::ToBase64String([IO.File]::ReadAllBytes("release.jks"))`)
     - `ANDROID_KEYSTORE_PASSWORD`, `ANDROID_KEY_ALIAS` (`mfa-provider`), `ANDROID_KEY_PASSWORD` (the same password as the keystore's)
   The jobs that build the app never see these. The `sign` job runs nothing but the Android SDK's `apksigner` and the JDK's `jarsigner`.
4. Protect the release tags and the rest of the repository as described in [repository-settings.md](repository-settings.md) (tag ruleset for `v*`, branch rules for `main`, Actions permissions, secret scanning, CodeQL). A tag starts a release build and unlocks the signing key, so who can push one matters most.

## One-time setup: the update key
Installed apps on computers only run an update signed with this key (ADR-0061). Until
`app/src-tauri/update-key.pub` holds its public half, they only link to the downloads page.
1. In `app/`: `pnpm tauri signer generate -w <a folder outside the repository>/mfa-update.key`, with a password.
2. Back up the key file and the password offline. **If they are lost, installed copies cannot update themselves.**
3. In the `release` Environment add the secrets `UPDATE_SIGNING_KEY` (the content of `mfa-update.key`) and `UPDATE_SIGNING_KEY_PASSWORD`.
4. Put the content of `mfa-update.key.pub` into `app/src-tauri/update-key.pub` and commit it.
5. The first version built with it has to be installed by hand.

## Each release
1. All tasks of the release are done; `scripts/check.sh` is green; CI on `main` is green. The release workflow checks the last part itself: it refuses a tag that is not on `main` or whose commit has no successful CI run, so no release is built from untested code.
2. Set the version in `app/src-tauri/tauri.conf.json` and add its section to `CHANGELOG.md` (`## [x.y.z] - date`). The workflow refuses a tag that does not match both.
3. Dry run (publishes nothing): **Actions, Release, Run workflow** on `main`. The `sign` job stops and waits for your approval (the Environment's required reviewer); approve it. Download the artifacts (they are kept 7 days) and try them: the Windows installer on a clean machine, the `.deb` or AppImage on Ubuntu, the `.rpm` (already installed and started by the workflow), the APK on a phone.
4. Tag and push: `git tag vX.Y.Z && git push origin vX.Y.Z`. The workflow builds everything again and creates a **draft** release with the installers, the APK and `SHA256SUMS.txt`, and the changelog section as its notes.
5. Read the draft, then publish it on GitHub. Mark a beta with **pre-release**: pre-releases are hidden from the `/releases/latest` link, so the site links to `/releases` instead (site/download.md). The first official beta, 0.14.0, is published that way.

## Dependencies changed?
Re-run `node scripts/supply-chain/cli.mjs notices` and commit `app/src/features/about/third-party-notices.txt`; CI fails when it is stale. The release attaches `mfa-provider.cdx.json` (CycloneDX) made by the same script.

## One identifier
The app is `dev.area51.mfaprovider` on every platform (ADR-0047). It is permanent once the app is on Google Play. A development build and an installed release on one PC share one vault folder.

## Not signed yet
Windows installers are unsigned, so SmartScreen warns; the release notes say so. Signing needs a code-signing certificate, a cost decision made later.

## Google Play (one key everywhere, ADR-0050)
1. Make the key with `scripts\make-android-key.ps1` (above).
2. Play Console, the app, **App signing** (Test and release, App integrity): download the PEPK tool and the encryption public key, run `java -jar pepk.jar --keystore=<release.jks> --alias=mfa-provider --output=output.zip --include-cert --rsa-aes-encryption --encryption-key-path=<encryption_public_key.pem>` (it asks for the passwords), then **Change key** and upload the ZIP. Only before the first release.
3. Each release the workflow builds the signed AAB next to the APK; both are attached to the draft release. Upload the `.aab` to a Play track. A Play version code can never be reused, so a rebuilt upload needs a new patch version.
