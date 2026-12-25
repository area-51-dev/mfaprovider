# TASK-0083: The draft release flattens the artifact folders

- Status: in-progress
- Created: 2026-12-25
- Updated: 2026-12-25
- Related ADRs: none; related: the v0.14.0 release

## Goal
The v0.14.0 release run built and signed everything, then the "Draft release" job failed at `sha256sum *`: the download keeps each artifact's bundle folder (`msi/`, `nsis/`, `deb/`, `appimage/`), and `sha256sum` refuses directories. The signing job already flattens its own folders the same way; the publish job never got that step, so no draft release was created and the phone install had to come from the workflow artifact instead.

## Acceptance criteria
- [ ] The publish step moves every nested file up one level before checksumming and creating the release.
- [ ] A re-tagged release produces the draft release with all packages, the signed APK/AAB, the SBOM and SHA256SUMS.txt.

## Decisions & notes (append-only, dated)
- 2026-12-25: Created from the failed v0.14.0 run. Fix: `find dist -mindepth 2 -type f -exec mv {} dist/ \;` before the unsigned check and the checksums. The tag v0.14.0 will move to the fixed commit once CI passes on it (the version job requires a green CI run on the tagged commit); no draft release exists yet, so nothing is lost by moving it.

## Progress log (append-only, dated)
- 2026-12-25: Workflow fixed; committing with the task file.
- 2026-12-25: The re-tagged run (v0.14.0 on 6f3148f) still failed at the same step: the flatten moved the files up, but the emptied folders (`msi/`, `nsis/`, `deb/`, `appimage/`) stayed, and `sha256sum` refuses directories even when empty. Added `find dist -mindepth 1 -type d -empty -delete` after the move. No draft release was created by any run, so nothing to clean up.

## Next step
Push this fix, wait for CI, move the v0.14.0 tag to the newest commit (it will carry the About what's-new section too), confirm the release run creates the draft release, then publish it as the first official beta.