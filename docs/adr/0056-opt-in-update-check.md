# ADR-0056: An opt-in update check, and what a network permission would cost

- Status: accepted (user, 2027-01-02: "create a \"check for update\" feature which also does the check everytime the app is opened")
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
Option 2, with one change the user asked for: on a computer the check runs **at every start and is on by default**; Settings can turn it off, and has a button to check at once. The app reads the list of releases (pre-releases included, drafts not), keeps only a version number, and offers to open the releases page. Nothing is downloaded or installed by itself. Phones get only the button that opens the releases page: no network permission.

## Consequences
- The desktop app now contacts GitHub at every start unless turned off. GitHub sees the computer's address and the time; nothing about the user or the vault is sent.
- The system's proxy applies to this request, unlike the icon fetch: the address is fixed, so there is nothing to guard.
- Android's posture is unchanged: no network permission in release builds.
- If the Play Store ever ships the app, re-check whether an in-app Android check is wanted at all.
