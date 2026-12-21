# TASK-0071: The Android signing key only reaches a signing job

- Status: in-progress
- Created: 2026-12-21
- Updated: 2026-12-21
- Related ADRs: ADR-0050
- Review findings: F-24, F-25 (TASK-0013, third pass)

## Goal
Build the Android release unsigned in a job with no secrets, and sign the APK and AAB in a separate job that only runs the Android SDK's signing tools, with the four secrets taken from a GitHub Environment that only `main` and `v*` tags can use. Dry-run artifacts live 7 days.

## Acceptance criteria
- [x] The Android build job has no access to any signing secret, and writes no keystore file
- [x] A `sign` job signs the APK with `apksigner` and the AAB with `jarsigner`, runs no third-party action, and fails clearly when the key is missing
- [ ] (written, not yet run in the workflow) The signed APK passes `apksigner verify` and the certificate fingerprint is printed in the log
- [x] The secrets are Environment secrets of `release`; `docs/release.md` says how to set up the Environment, its branch and tag rule, a required reviewer and a ruleset for `v*` tags
- [x] Every artifact of the release workflow has `retention-days: 7`

## Decisions & notes (append-only, dated)
- 2026-12-21: Part of the release preparation (TASK-0066); the user asked for all findings of the third review pass to be addressed before the first release.

## Progress log (append-only, dated)
- 2026-12-21: Task created.
- 2026-12-21: Written: the `android` job builds unsigned with no secret; the `sign` job (environment `release`) runs apksigner and jarsigner; publish downloads only `{windows,linux,fedora,android,sbom}` and fails on any file with `unsigned` in its name; artifacts kept 7 days (unsigned: 1). The signing commands were tried locally with a throwaway key: apksigner signed and verified a real APK, jarsigner signed and verified a zip, both with passwords taken from environment variables. The workflow parses (js-yaml). Not run on GitHub.

## Next step
The user makes the Environment `release` and its four secrets (docs/release.md, step 3) and the tag ruleset; then the dry run shows whether `sign` works, and the certificate fingerprint it prints must equal the one on Google Play's App signing page.

## Dry run 1 (2026-12-21)
All build jobs green; sign job failed: artifact paths are nested, so `unsigned/*.apk` found nothing. Fixed by flattening before signing. Next: rerun dry run, compare certificate fingerprint with Google Play.
