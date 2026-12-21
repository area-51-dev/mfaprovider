# TASK-0066: Release pipeline, changelog and notices (first publishable version)

- Status: open
- Created: 2026-12-20
- Updated: 2026-12-21
- Related ADRs: ADR-0002
- Review findings: TASK-0013 F-18, F-20, F-21, F-23, criterion 4 and 6

## Goal
Everything between "the code is good" and "a person can download it": a release workflow that builds Windows and Linux installers and a signed Android APK from a tag, a CHANGELOG, third-party licence notices shipped with the app, an SBOM, and a release checklist.

## Acceptance criteria
- [x] (written, not yet run) Release workflow (on a `v*` tag): Windows installer (NSIS/MSI), Linux (deb, rpm and AppImage, built on `ubuntu-22.04` so that they also install on older distributions), Android release APK signed with a keystore taken from repository secrets; artifacts attached to a draft GitHub release with checksums. Never runs on a pull request or a branch.
- [x] (written, not yet run) Fedora: an `.rpm` built and smoke-tested inside a Fedora container, attached to the release.
- [x] (written, not yet run) Android: signing config reads keystore path and passwords from environment, so no secret is in the repo; local unsigned builds still work.
- [ ] Windows: unsigned installers are built; signing is left as a documented step until the user decides (cost). SmartScreen warning documented in the release notes.
- [x] F-21: a `THIRD-PARTY-NOTICES` text generated from the dependency trees (Rust and npm), compiled into the app and reachable from the About screen (ADR-0049). Written and tested locally; not yet seen in an installer.
- [x] F-20: `CHANGELOG.md` (Keep a Changelog), built from the done tasks, with the first release section.
- [x] (written, not yet run in the workflow) SBOM (CycloneDX) for the Rust and npm trees, attached to the release (ADR-0049).
- [x] F-18: the `cross-spawn` findings are fixed by a lockfile refresh; the two moderate `minimatch` findings (dev tool `shadcn`, not shipped) are recorded as an exception in `docs/threat-model.md`.
- [x] ADR statuses settled before release (0023, 0024, 0028, 0033 accepted; 0010 and 0035 deliberately left proposed: not built, not in the first release).
- [x] The release checklist (`docs/release.md`): version, changelog, checks, tag, verify downloads, how to publish.
- [ ] A dry run: a tag on a branch fork or a `workflow_dispatch` run produces the artifacts; the Windows and Linux installers install and start; the signed APK installs on the phone.

## Decisions & notes (append-only, dated)
- 2026-12-20: Needs from the user: the Android release keystore (made by the user and kept offline; only its secrets go into GitHub), whether to buy Windows code signing, the first version number and where it is published (GitHub Releases is assumed).

- 2026-12-20 (user): Windows ships **unsigned** first. Windows installers and Android APKs are published as **GitHub Releases**; the Google Play Store is a later step the user will do together with Claude. The first release is **0.11.0**; the version number is revisited when the security review is finished. Still needed: the Android release keystore, made by the user.

- 2026-12-20: Linux packages are built by CI on Linux (Tauri makes deb, rpm and AppImage in one build); not testable from the Windows dev machine. Flatpak/Flathub and an AUR package are possible later.

- 2026-12-20 (user): Fedora builds are wanted. The RPM is built in a `fedora:latest` container in CI (so it links Fedora libraries), then installed with `dnf` in the same job and started under Xvfb as a smoke test. A COPR repository for `dnf install` and updates is a later step.

- 2026-12-20: Workflow design: no third-party release action (only the pinned ones and the `gh` tool of the runners); only the last job has `contents: write`, and only on a tag; a manual run is a dry run that publishes nothing. The version job refuses a tag that does not match `tauri.conf.json` or a CHANGELOG section.

- 2026-12-20: Dry run 1 (50632974644): the Android release APK built (R8 and the keep rules are accepted, unsigned without secrets); all three desktop builds failed on the bundle identifier (underscore). ADR-0046: desktop release builds use `dev.area-51.mfaprovider` through `--config`.

## Progress log (append-only, dated)
- 2026-12-20: Task created.
- 2026-12-20: Written: `.github/workflows/release.yml` (windows, linux on ubuntu-22.04, fedora container with dnf install and an Xvfb start, android, draft release), Android signing from the environment in `build.gradle.kts`, `CHANGELOG.md`, `docs/release.md` (key creation and secrets). Nothing of it has been run yet.
- 2026-12-20: Notices and SBOM: `scripts/supply-chain/` (collect, notices, sbom, cli, tests), `third-party-notices.txt` committed and shown from About ("Third-party licences", lazy chunk), freshness checked in `scripts/check.sh` and CI, `sbom` job in release.yml (ADR-0049).

- 2026-12-20: Code review of 5a7cd16 (medium): fixed locale-dependent sort, silent missing licence texts (now an explicit section; `COPYRIGHT` files matched), non-SPDX licence strings in the SBOM, unhandled chunk load failure, lax CLI arguments. Not done: per-version notes in the 20 closed tasks (TASK-0070) because the files do not record them; the `sbom` job still needs its dry run.

- 2026-12-21 (user): ADR-0050: our own key signs the APK and the AAB, and goes to Play as the app signing key. Workflow now builds `--apk --aab`. Not yet run.

- 2026-12-21: Release gate: the `version` job refuses a tag that is not on `main` or whose commit has no successful CI run (checked against the API for known commits). `docs/repository-settings.md` (tag and branch rulesets, Actions permissions, secret scanning, CodeQL, 2FA) and `SECURITY.md` written; those settings are the owner's to make in GitHub.

- 2026-12-21 (user): the first release is 1.0.0 (version bumped in tauri.conf.json and CHANGELOG; Android version code 1000000). F-26 is skipped for it. Not tagged.

## Next step
State on 2026-12-21: notices, SBOM, F-18, ADR statuses and the third security review are done (TASK-0013); the review fixes F-24, F-25 (signing only in the `sign` job, Environment `release`) and F-29 are written (TASK-0071, 0075), F-27, F-28 are done, F-26 is open (TASK-0072).
1. The user makes the key (`scripts/make-android-key.ps1`), exports it to Play (PEPK, ADR-0050), makes the Environment `release` with its four secrets and a required reviewer, and the `v*` tag ruleset (docs/release.md).
2. Claude starts the dry run (`gh workflow run release.yml --ref main`, never poll, `gh run watch`); the user approves the `sign` job; the user installs the signed APK and checks that the printed certificate equals Google Play's; Windows/Linux/Fedora artifacts are tried.
3. Remaining: the Windows SmartScreen note, F-26 decision, the version number, the tag. Never tag or change the version without the go-ahead.
- 2026-12-21 (user): changed the first release to 0.12.0 (nothing was tagged or uploaded to Play; Android version code 12000). Replaces the 1.0.0 line above.
- 2026-12-21 (user): versions may be raised freely while below 1.0; the first release goes out as a 0.x testing release (now 0.13.0, Android version code 13000). The Play app name stays plain; "testing" is said in the description, on the site and by using Play's testing tracks.
