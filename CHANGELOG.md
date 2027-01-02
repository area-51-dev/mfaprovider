# Changelog

All notable changes to this project are written here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and [Semantic Versioning](https://semver.org/): a major
version for a change that breaks what people rely on, a minor one for a new feature, a patch for a fix. The
Android version code is derived from it (0.13.0 is 13000), so a version can never go down.

## [0.19.0] - unreleased
### Added
- Settings: "Delete vault" removes this device's vault after the password; sync files are not touched (ADR-0063).

### Fixed
- A copied code or secret is cleared from the clipboard even when the app has lost the focus; copies are marked to stay out of clipboard history (ADR-0062).

## [0.18.0] - unreleased
### Added
- Computers: the app can install an update itself after you confirm; it shows the notes, the file and its size, and only runs a package signed with the project's update key (ADR-0061). Needs that key; until then it links to the downloads page.
- Phones installed from Google Play link to the app's page there.
- Windows: the vault locks when the computer sleeps or the screen is locked.

### Changed
- Linux: the preview warning says what the risk is, and must be acknowledged once.

## [0.17.0] - unreleased

Fixes from a full code review (TASK-0091), and the update check.

- **Moving between syncs:** an account moved to another sync, or into or out of "this device only", now leaves the old sync file, after a confirmation. Deleting a folder never changes where its accounts sync (ADR-0059).
- **Update check (desktop):** at every start, on by default, with a Settings switch and a "Check for updates" button. Nothing is downloaded by itself (ADR-0056).
- **Tauri 3 (alpha):** the app is now built on a pre-release of Tauri 3, which fixes the `glib` advisory. The Linux build says it is a preview (ADR-0060).
- **Fixed:** a shown sync secret never hid itself; the icon fetch could go through a proxy; merging folders could drop an account that differed only in website or picture; failures showed as successes. Also: a password change that worked could be reported as failed; so could a phone sync write; two writers could share a temporary file; import "Replace" dropped notes, tags and website; the duplicate check restarted every second.

## [0.16.0] - unreleased

Icons for accounts and folders, and the app's first opt-in network path (TASK-0088, ADR-0057).

- **Icons on accounts and folders:** upload a PNG or JPEG and it is stored, downscaled to at most 64×64, inside the encrypted vault; it shows on the item's card and travels with export and sync. Folders keep their named icons and can add an image on top.
- **A website per account:** the account editor gains a website field, shown on the card.
- **Favicon fetch (desktop, opt-in):** a new Settings switch — off by default — makes the account editor offer to fetch the website's own icon. Each press is one guarded request: the site's own public address only, image content only, size and time caps, at most three redirects, each re-checked. The phone apps never fetch; icons reach them through sync.

## [0.15.0] - unreleased

Control over the update notices the 0.14.0 beta introduced (TASK-0086).

- **Notice control:** Settings gains "Show update notices"; turning it off silences the what's-new dialog and any later notice dialog, while the About page keeps listing every version's notes.
- **Missed notes are queued:** a device that updates past a version without seeing its notes shows them together, newest first, instead of skipping ahead.

## [0.14.0] - unreleased

The testing round after the first public release: getting a vault from one device to another, and cleaning up what testing brought in (TASK-0078, TASK-0080, TASK-0081, TASK-0082).

- **Encrypted export:** the whole vault saves to one encrypted `.mfaexport` file (chosen through the system's file picker; the encrypted bytes never pass through the web view) and imports back into any device or app copy (ADR-0052).
- **One conflict view:** sync and import conflicts are gathered in a single notice instead of arriving one by one, and it says which side each folder or account came from (TASK-0080).
- **Folder group merge:** folders that share a name under the same parent are offered as one group; merging keeps a single folder however many copies there were, and accounts that differ only in what the person sees are kept unless you say otherwise (TASK-0081, ADR-0054).
- **Duplicate marks:** accounts that produce the same code are marked on their cards, and the mark shows the whole group of accounts holding that code. The comparison merges each account's stored parameters with the defaults, so an account that leaves a parameter out matches one that stores it explicitly (TASK-0082, ADR-0055). The warning reads "Some items appear more than once".
- **What's new:** after an update, a short dialog lists what changed in that version, once per version; the About page keeps every version's notes to look back at (TASK-0085).

## [0.13.0] - unreleased

First public release, as a testing release: version 0.x says the app is new, and sync in particular has had little use outside the project's own tests. Sync notices name the source, what came in and the folders (TASK-0077).

### What the app does
- **Codes:** TOTP, HOTP and Steam Guard. Add an account by scanning a QR code (camera or image), from a link or by hand; import from other authenticator apps.
- **Vault:** one encrypted file per device, opened with a device password, or with a fingerprint on Android. Accounts can be put in folders, which can be merged and sorted. Look-alike accounts are pointed out.
- **Sync, without a server:** devices share an encrypted sync file that your own cloud app carries (OneDrive, Google Drive, Syncthing and others). Several sync targets, a history of what came in and went out, honest status of each sync, **Change sync password**, **Reconnect to file** after the file was deleted or renamed, and a non-secret file fingerprint to compare what two devices see.
- **Sync names:** every sync has a name, kept in the sync file and shown by every device. Your password manager files the sync password and secret under it, so several syncs no longer overwrite each other's entries. Renaming reaches the other devices, which say so. Names are unique on a device.
- **Sync secret by QR code:** scan the secret's QR code when joining, or copy it (the clipboard is emptied after 30 seconds).
- **Licences and SBOM:** the licences of everything bundled are shown in About, and a CycloneDX bill of materials is attached to the release.
- **Windows and Android** (Linux packages: Debian/Ubuntu `.deb`, Fedora `.rpm`, AppImage).

### Security
- XChaCha20-Poly1305 with Argon2id (cost tuned to the device, bounded when reading a file); the vault key is wrapped by the Android Keystore for fingerprint unlock; secrets are wiped from memory where the platform allows.
- A written threat model and a first security review: [docs/threat-model.md](docs/threat-model.md). Fixed from it: CI actions pinned and kept current, no network permission in the Android release, no cloud backup of the app's data, old vault copies removed when the password changes, tighter limits for untrusted files, Windows screen-capture protection in release builds.
- The Windows installers are **not code-signed** yet: Windows SmartScreen will warn when you run them. Check the SHA-256 sums published with the release.

### Known limits
- Sync has had little real-world testing. See [docs/sync.md](docs/sync.md) for what is covered and what is not.
- The clipboard is cleared by a timer in the app only (see the threat model).
