# ADR index

| ADR | Title | Status |
|-----|-------|--------|
| [0001](0001-record-decisions.md) | Record decisions as ADRs and tasks as files | accepted |
| [0002](0002-tech-stack.md) | Tauri 2: Rust core + React/Tailwind/shadcn UI | accepted |
| [0003](0003-security-model.md) | Vault encryption and authentication model | accepted |
| [0004](0004-vault-and-export-formats.md) | Vault, export formats, import sources | accepted |
| [0005](0005-repo-layout-and-practices.md) | Repo layout, architecture, practices | accepted |
| [0006](0006-scope-and-open-questions.md) | MVP scope, non-goals, open questions | accepted |
| [0007](0007-otp-type-extensions.md) | OTP types as sandboxed WASM extensions | accepted |
| [0008](0008-sync.md) | Sync via user-selected cloud file | accepted; its same-password rule is replaced by 0018 |
| [0009](0009-license.md) | Open-source licence (AGPL-3.0-or-later) | accepted |
| [0011](0011-vault-file-format-v1.md) | Vault file format v1 (layout, key slot, payload, bounds) | accepted; what a password change rewrites is replaced by 0027 |
| [0012](0012-ipc-type-generation.md) | Typed IPC: `ts-rs` DTOs + hand-written client (not `tauri-specta`, still rc) | accepted |
| [0013](0013-qr-image-decoding.md) | QR image decoding: `rqrr` + `png` + `zune-jpeg` with hard input limits | accepted |
| [0010](0010-self-hosted-server-mode.md) | Self-hosted server mode (web access to codes); supersedes ADR-0006's "no server" non-goal | proposed |
| [0014](0014-password-protected-zip-import.md) | Password-protected ZIP import: `zip` crate, minimal features, hard limits | accepted |
| [0015](0015-android-application-id-differs-from-code-namespace.md) | Android application id keeps the underscore; code namespace does not (`applicationId` vs `namespace`) | superseded by 0047 |
| [0016](0016-android-biometric-unlock-plugin.md) | Android biometric unlock: own Kotlin plugin, Keystore key bound to the biometric, core unlocks with a key | accepted; biometric unlock surviving a password change is replaced by 0027 |
| [0017](0017-file-picker-does-not-lock.md) | The trip to a phone's file picker does not lock the vault (one departure, 2 minutes) | accepted |
| [0018](0018-sync-keys-secrets-and-merge-rules.md) | Sync: separate master key for the sync file, opened by sync password + sync secret; separate device passwords (replaces ADR-0008's same-password rule); merge rules | accepted |
| [0019](0019-sync-storage-providers.md) | Sync storage providers: one interface with declared guarantees, per-device provider settings, tolerance of old reads | accepted |
| [0020](0020-device-password-before-changing-sync.md) | Sync: the device password again before changing keys, file or turning sync off; only a missing or broken file is repaired | accepted |
| [0021](0021-password-manager-names.md) | Password managers: a user name per secret, one secret per form | accepted |
| [0022](0022-no-browser-menu-or-shortcuts.md) | No browser menu or shortcuts in the app; accounts get their own menu | accepted |
| [0023](0023-no-menu-on-desktop-password-boxes.md) | Password boxes: eye button, no context menu on desktop | accepted |
| [0024](0024-password-strength-meter.md) | New passwords are rated (zxcvbn, in the core) and must be at least "Fair" | accepted |
| [0025](0025-device-password-before-moving-the-sync-file.md) | The device password before moving the sync file | accepted |
| [0026](0026-choosing-the-sync-file-on-desktop.md) | Choosing the sync file on desktop: a dialog owned by the Rust side | accepted |
| [0027](0027-protecting-the-local-vault-after-a-leak.md) | Protecting the local vault: a new vault key on every password change (replaces that part of ADR-0011 and ADR-0016); a second secret is not decided | accepted |
| [0028](0028-password-manager-screens-do-not-lock.md) | A password manager's screen on a phone does not lock the vault (the ADR-0017 excuse, on focusing a password box, plus one follow-up trip) | accepted |
| [0029](0029-android-sync-file-access.md) | How the phone reads and writes the sync file: a Kotlin plugin (SAF), `StorageProvider` on top | accepted |
| [0030](0030-folders.md) | Folders, and a versioned vault format v2 with typed records and a migration chain; cards and search across both | accepted |
| [0032](0032-automatic-sync.md) | Automatic sync rounds: while unlocked, after changes, on return and by interval; quiet failures; per-device setting | accepted |
| [0033](0033-opening-the-project-link.md) | Opening the project link with the official opener plugin, only for one fixed address | accepted |
| [0034](0034-sync-targets.md) | Sync targets: each folder syncs to its own file, on any provider (format v3, per-target sync rounds) | accepted |
| [0035](0035-storage-provider-plugins.md) | Storage providers as plugins: one provider interface, local file built in, network providers as sandboxed WebAssembly plugins; spike first | proposed |
| [0036](0036-sync-around-locking.md) | Sync before locking (Lock button, leaving the screen; 10 s, bounded) and after unlocking; no sync while locked, no keys outside the vault | superseded by 0038 |
| [0037](0037-check-sources-after-unlock.md) | Look for changes in every sync source after unlocking; wait screen when something is found, with a confirmed way out; conflicts reported, merge rules unchanged | accepted; wait screen replaced by 0038 |
| [0038](0038-background-sync-without-keys.md) | Short visits: no wait screen; seal the upload on locking; fetch encrypted files without keys; merge at unlock | accepted |
| [0039](0039-merging-folders.md) | Merge two folders: pick the one that stays, preview, drop identical accounts, ask about near-duplicates | accepted |
| [0040](0040-ignore-bytes-after-the-sync-file.md) | A sync file ends where its header says; later bytes are ignored; the phone truncates and reads back | accepted |
| [0041](0041-say-who-keeps-the-sync-file.md) | Say which app keeps the sync file, and open it on request | accepted |
| [0042](0042-device-counts-in-the-sync-file.md) | Device counts in the sync file: joined and current masks inside the body | rejected |
| [0043](0043-activity-history.md) | Activity history kept inside the encrypted vault, per device | accepted |
| [0044](0044-notice-tones.md) | One Notice component with four tones (info, success, warning, error), icon and colour each | accepted |
| [0045](0045-password-change-removes-old-copies.md) | Changing the device password removes the old-format copies | accepted |
| [0046](0046-desktop-release-identifier.md) | Desktop release builds use a valid bundle identifier (separate data folder from development builds) | superseded by 0047 |
| [0047](0047-one-app-identifier.md) | One app identifier (`dev.area51.mfaprovider`) on every platform | accepted |
| [0048](0048-sync-name-in-the-file.md) | The sync name lives in the sync file (format version 2); per-sync names in password managers; unique per device | accepted |
| [0049](0049-third-party-notices-and-sbom.md) | Third-party notices and SBOM from our own script, not extra tools | accepted |
| [0050](0050-one-android-signing-key.md) | One Android signing key for GitHub and Google Play: our own, uploaded as the Play app signing key | accepted |
| [0052](0052-export-file.md) | The export file is a vault file made for the purpose: accounts and optionally folders, sealed with a password chosen at export | proposed |
| [0053](0053-multiple-vaults.md) | Multiple vaults in one app, each with its own password; the app lists them, a general password gates the list | proposed |
| [0054](0054-merge-folder-group.md) | Merging a group of same-named folders in one go: the merge screen shows all of them and one merge leaves one | proposed |
| [0055](0055-duplicate-card-marks.md) | Marking duplicates on their cards, and filtering by the same code | proposed |
| [0056](0056-opt-in-update-check.md) | An opt-in update check: desktop in-app behind a setting, browser link elsewhere; no network permission on Android | accepted |
| [0057](0057-account-icons.md) | Account and folder icons: uploads, plus an opt-in desktop-only fetch of the entry's own site favicon; nothing from a third party | accepted |
| [0058](0058-android-icon-fetch-and-internet-permission.md) | Android icon fetching would need the INTERNET permission, which is not a per-use choice; keep phones offline or accept the capability | proposed |
| [0059](0059-records-that-change-sync-target.md) | What happens to an account that changes sync target, and to the contents of a deleted folder | accepted |
| [0060](0060-tauri-3-alpha.md) | Build on the Tauri 3 alpha to clear the GTK advisories; Linux is marked a preview | accepted |
| [0061](0061-in-place-updates.md) | In-place updates on computers: signed packages, only after confirmation | accepted |
| [0062](0062-copy-from-native-code.md) | Codes and secrets are copied and cleared by native code | accepted |
| [0063](0063-delete-vault.md) | Deleting the vault removes this device's data only | accepted |
