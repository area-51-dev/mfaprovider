# TASK-0097: In-place update with a clear confirmation, and a better Linux warning

- Status: in-progress (code done; needs the update key and a real release)
- Created: 2027-01-02
- Updated: 2027-01-02
- Version: 0.18.0
- Related ADRs: ADR-0056, ADR-0060, ADR-0061

## Goal
The user: the warning should say what the issue is, appear in "What's new" and ask for confirmation; "Check for updates" should read the same way and say what is being downloaded; on agreement the app downloads, closes and lets the update happen.

## Acceptance criteria
- [x] Linux: the warning names the issue, is part of "What's new", and needs "I understand" (shown even if update notices are off)
- [x] The update dialog shows version, release notes, warnings, file name and size, and downloads only after confirmation
- [ ] Download progress and errors are shown; a failed or refused package leaves the installed app as it is
- [x] The app locks the vault, closes and the installer runs
- [x] Android installed from Google Play links to its Play page; other installs keep the downloads page
- [ ] A package with a wrong signature is refused (test)
- [x] Release workflow signs the packages and publishes the update manifest
- [ ] Tried from one real version to the next on Windows and one Linux package

## Plan
1. Warning (no dependency on the rest). Text: "This Linux version is built on an alpha (pre-release) of Tauri 3, the framework that draws its window. We moved to it to fix a known flaw in a library the old version used. It has had little testing on Linux: it may fail to start, close unexpectedly or show broken screens. Your accounts are stored and encrypted as before, but keep another way to sign in, such as recovery codes or a second device." Replace the permanent banner; keep the download page in step.
2. The user creates the updater key pair and stores it (steps to be written in `docs/release.md`).
3. Release workflow: sign in the existing separate signing job only; build the manifest; attach both.
4. App: Rust command for "what is new" and one for "download and install"; replace today's notice with the dialog. The check finds the newest release (pre-releases too), then reads its manifest.
5. Threat model: new download-and-run path.
6. Android: ask the system which app installed this one. Play Store: a button to
   `market://details?id=dev.area51.mfaprovider`. Anything else: the downloads page. The app is not
   on Play yet, so a Play link for other installs would lead nowhere.

## Decisions & notes (append-only, dated)
- 2027-01-02: "do not use" in the request is read as meaning the Linux warning; to be confirmed.

- 2027-01-02: Plan approved. User: the phone app should also link to the Google Play update.

## Progress log (append-only, dated)
- 2027-01-02: Planned; nothing implemented.

- 2027-01-02: Steps 1 and 3-6 implemented. Signing with `--app-version` tried with a throwaway
  key. Not tried: the workflow's signing job, a real download and install, signature refusal
  (the plugin's check; we have no test of it), the Play link on a phone.

## Next step
The user creates the update key (docs/release.md). Then a release dry run, and one real update
from a version with the key to the next.
