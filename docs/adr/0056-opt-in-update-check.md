# ADR-0056: An opt-in update check, and what a network permission would cost

- Status: proposed
- Date: 2026-12-26
- Related tasks: TASK-0087

## Context
The app has no server of ours (ADR-0006; ADR-0010 proposes one and is not accepted), so the only place update information exists is the GitHub releases page. The user asked whether the app can check for updates and whether that check can be an optional opt-in.

The security posture makes this awkward on Android:

- Release Android builds carry no `INTERNET` permission (the threat model's F-02 fix, 2026-12-20); only debug builds declare it.
- Android grants permissions at install time. A settings toggle cannot grant or withhold `INTERNET` afterwards, so on Android an "opt-in" can only mean one of: the permission is in the manifest and every network call sits behind the toggle (the permission is present even while the feature is off), or a second build variant carries the permission.
- The desktop web view's CSP allows no connections but IPC (threat model, platform surface), and the app calls no network code of its own; the Rust side links `reqwest` only through `tauri`. On desktop the operating system provides the network, so a toggle there gates the code path honestly.
- When the app reaches the Play Store, the store itself updates Android installs; a sideloaded Android install updates by replacing the APK, which the user already does by choice.

## Options considered
1. No in-app check anywhere; a "Check for updates" button opens the GitHub releases page in the browser. No permission on any platform; the check is manual.
2. Option 1 everywhere, plus a real in-app check on desktop behind an opt-in setting (Rust-side HTTP to the GitHub releases API, compared against the running version, a notice with a link; never an automatic download). Android keeps the browser link.
3. The in-app check on every platform behind an opt-in setting, with `INTERNET` back in the release Android manifest. The permission is present even while the feature is off, which undoes the F-02 reduction; a compromised or malicious build could phone home without needing the user's consent twice.
4. Two Android build variants, one with and one without `INTERNET`, same application id and signing key so either replaces the other and the vault survives. Doubles the release artifacts and asks every user to pick a variant.

## Decision
Proposed: option 2. Desktop gets a "Check for updates" setting, off by default; when on, the app asks GitHub for the newest release tag and shows a notice when it is newer than the running version, with a link to the release page. Android (and desktop while the setting is off) gets the browser link, which needs no permission and no server of ours. Option 3's cost — a network permission in every release build — is not worth a convenience the store or a sideload already covers on Android; option 4's extra variant is not worth the confusion.

## Consequences
- The desktop build grows its first network code path, bounded to one address and one setting; the threat model's network section and the CSP discussion must be updated when this is accepted (Rust-side HTTP does not pass the web view's CSP).
- Android's posture is unchanged: no network permission in release builds.
- Follow-up if the Play Store ever ships the app: re-check whether an in-app Android check is wanted at all, since the store updates installs.