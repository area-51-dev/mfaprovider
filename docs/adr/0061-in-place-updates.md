# ADR-0061: In-place updates on computers, with signed packages

- Status: accepted (user, 2027-01-02: "i approve it :) looks fine")
- Date: 2027-01-02
- Related tasks: TASK-0097
- Related ADRs: ADR-0056 (this replaces its "nothing is downloaded or installed by itself")

## Context
The user wants: when they agree to an update, the app downloads it, closes itself and lets the update happen. An app that installs what it downloads runs whatever the download contains, so it must be able to tell a real package from a swapped one. A checksum file in the same release does not: whoever can swap the package can swap the checksum.

## Options considered
1. `tauri-plugin-updater` (3.0.0-alpha.3, matching our Tauri): packages are signed with our own key pair, the public key is built into the app. Handles Windows installers, `.deb`, `.rpm` and AppImage.
2. Our own download and launch code: we would write the signature check and four installers ourselves.
3. Download only, the user runs the file: not what was asked.

## Decision (proposed)
Option 1, called from Rust only; the web view gets no plugin permission. Nothing is downloaded before the user confirms, after seeing the version, its release notes, the file and its size. Phones keep the button to the downloads page: installing from inside the app needs the network and install permissions (F-02).

## Consequences
+ A swapped or damaged package is refused. This needs no paid code-signing certificate.
- A new private key, kept as a secret of the `release` environment and backed up offline. If it is lost, installed copies cannot update themselves; if it leaks, someone who can also publish a release can push code to users.
- Release notes come from GitHub and are not signed: shown as plain text, never as links or markup.
- The first version with the updater has to be installed by hand.
- The updater is itself alpha software.
