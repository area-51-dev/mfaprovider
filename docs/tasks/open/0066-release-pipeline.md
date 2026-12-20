# TASK-0066: Release pipeline, changelog and notices (first publishable version)

- Status: open
- Created: 2026-12-20
- Updated: 2026-12-20
- Related ADRs: ADR-0002
- Review findings: TASK-0013 F-18, F-20, F-21, F-23, criterion 4 and 6

## Goal
Everything between "the code is good" and "a person can download it": a release workflow that builds Windows and Linux installers and a signed Android APK from a tag, a CHANGELOG, third-party licence notices shipped with the app, an SBOM, and a release checklist.

## Acceptance criteria
- [ ] Release workflow (on a `v*` tag): Windows installer (NSIS/MSI), Linux (deb, rpm and AppImage, built on `ubuntu-22.04` so that they also install on older distributions), Android release APK signed with a keystore taken from repository secrets; artifacts attached to a draft GitHub release with checksums. Never runs on a pull request or a branch.
- [ ] Fedora: an `.rpm` built and smoke-tested inside a Fedora container, attached to the release.
- [ ] Android: signing config reads keystore path and passwords from environment, so no secret is in the repo; local unsigned builds still work.
- [ ] Windows: unsigned installers are built; signing is left as a documented step until the user decides (cost). SmartScreen warning documented in the release notes.
- [ ] F-21: a `THIRD-PARTY-NOTICES` file generated from the dependency trees (Rust and npm) is bundled with each installer and reachable from the About screen.
- [ ] F-20: `CHANGELOG.md` (Keep a Changelog), built from the done tasks, with the first release section.
- [ ] SBOM (CycloneDX) for the Rust and npm trees, attached to the release.
- [ ] F-18: the dev-only `pnpm audit` findings are upgraded or recorded as an exception in `docs/`.
- [ ] ADR statuses settled before release (0010, 0023, 0024, 0028, 0033, 0035: accept, reject or defer each).
- [ ] The release checklist (`docs/release.md`): version, changelog, checks, tag, verify downloads, how to publish.
- [ ] A dry run: a tag on a branch fork or a `workflow_dispatch` run produces the artifacts; the Windows and Linux installers install and start; the signed APK installs on the phone.

## Decisions & notes (append-only, dated)
- 2026-12-20: Needs from the user: the Android release keystore (made by the user and kept offline; only its secrets go into GitHub), whether to buy Windows code signing, the first version number and where it is published (GitHub Releases is assumed).

- 2026-12-20 (user): Windows ships **unsigned** first. Windows installers and Android APKs are published as **GitHub Releases**; the Google Play Store is a later step the user will do together with Claude. The first release is **0.11.0**; the version number is revisited when the security review is finished. Still needed: the Android release keystore, made by the user.

- 2026-12-20: Linux packages are built by CI on Linux (Tauri makes deb, rpm and AppImage in one build); not testable from the Windows dev machine. Flatpak/Flathub and an AUR package are possible later.

- 2026-12-20 (user): Fedora builds are wanted. The RPM is built in a `fedora:latest` container in CI (so it links Fedora libraries), then installed with `dnf` in the same job and started under Xvfb as a smoke test. A COPR repository for `dnf install` and updates is a later step.

## Progress log (append-only, dated)
- 2026-12-20: Task created.

## Next step
Ask the user for the decisions above; meanwhile the CHANGELOG and notices generation need none.
