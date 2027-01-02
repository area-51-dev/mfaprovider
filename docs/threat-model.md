# Threat model

Status: first review, 2026-12-20 (TASK-0013). Read-only code review of the tree at `main` plus the uncommitted sync work in progress; no penetration test, no review of a release binary, no device test. Every claim cites the file that backs it. Things not checked say so. Design intent lives in the ADRs ([0003](adr/0003-security-model.md), [0011](adr/0011-vault-file-format-v1.md), [0016](adr/0016-android-biometric-unlock-plugin.md), [0018](adr/0018-sync-keys-secrets-and-merge-rules.md), [0027](adr/0027-protecting-the-local-vault-after-a-leak.md)); gaps are numbered F-nn and listed with fixes in [TASK-0013](tasks/open/0013-mvp-security-review-and-release.md).

## Assets

| Asset | Where it lives | Notes |
|---|---|---|
| OTP seeds (TOTP/HOTP/Steam) | Inside the encrypted vault body; in memory as `Secret` (zeroized on drop, redacted `Debug`) while unlocked | The asset the whole app exists to protect. |
| Master (device) password | In the user's head; in memory only while typed or being checked | Never stored, not even hashed ([ADR-0011](adr/0011-vault-file-format-v1.md)). |
| Vault key (VK) | Wrapped by the password-derived key in the vault header; wrapped by an Android Keystore key in `biometric.wrap`; in memory while unlocked | New VK on every password change ([ADR-0027](adr/0027-protecting-the-local-vault-after-a-leak.md)). |
| Sync master key, sync secret (128 bit), sync password | Master key and secret inside the encrypted vault; sync file header holds the master key locked by password and secret | Secret is never in the sync file (`core/mfa-core/src/vault/sync_secret.rs`). |
| Generated codes | Shown in the UI, copied to the clipboard on request | Short-lived, but a stolen code is a login. |
| Account names, issuers, notes, history | Inside the encrypted body | Metadata about where the user has accounts. |
| Vault file `vault.mfa` and old-format copies `vault.mfa.v<n>.bak` | App data directory | Ciphertext. The copies are removed when the device password is changed (ADR-0045). |
| The app itself (installers, updates) | GitHub, package registries | Supply-chain target. |

## Attackers

### A1. Stolen device, locked, app closed
- Has: `vault.mfa`, `.bak` copies, `biometric.wrap` (Android), the OS.
- Mitigations: XChaCha20-Poly1305 body, random 256-bit VK wrapped by Argon2id of the NFKC-normalised password; header authenticated so cost cannot be lowered (`core/mfa-core/src/vault/container.rs`, `kdf.rs`). Cost is tuned on the device for about 500 ms, up to 256 MiB (`app/src-tauri/src/platform.rs`); format floor 19 MiB / 2 passes / 1 lane (OWASP minimum), ceiling 1 GiB / 20 / 16. Password must rate at least "Fair" (zxcvbn, [ADR-0024](adr/0024-password-strength-meter.md), proposed). Every body save uses a fresh random 24-byte nonce (`seal_body`); XChaCha20 makes random nonces safe. Android: Keystore key needs a strong biometric on that very cipher, is invalidated by a new enrolment (`KeystorePlugin.kt` `createKey`), and the wrap is deleted when invalidated.
- Residual: offline guessing is limited only by password strength and Argon2 cost. There is no online throttle on unlock attempts (F-17); against file theft it would not matter. A full-disk image of a running or hibernated machine may hold memory pages (no `mlock`, F-12).

### A2. Stolen device, unlocked, or unattended
- Mitigations: idle lock with a 1 s ticker (`app/src-tauri/src/lib.rs` `spawn_idle_ticker`), lock on minimise and on Android background ([ADR-0017](adr/0017-file-picker-does-not-lock.md), [ADR-0028](adr/0028-password-manager-screens-do-not-lock.md) allow short excused departures); locking drops the zeroizing key and data (`VaultSession::lock`). On Windows it also locks when the computer suspends or the session is locked (`app/src-tauri/src/power.rs`); **Linux does not yet**, and relies on the idle lock. Showing a seed, changing the password, and the sync secret each need the device password again (`service.rs` `reveal_secret` calls `verify_password`; `session.rs` `change_password`; `sync_reveal_secret`). Biometric unlock falls back to the password after a set number of days (`set_biometric_reprompt_days`).
- Residual: while unlocked, codes for every account are visible and can be copied. A poisoned mutex locks the vault before reuse (`commands.rs` `AppState::service`).

### A3. Someone with the sync file only
- Needs the sync secret (128 random bits) and the sync password; the master key is locked by Argon2id(password) bound to the secret with HKDF-SHA-256 (`core/mfa-core/src/vault/sync_file.rs` `unlock_key`). Header is authenticated and bound into the body AAD. File reveals magic, sync id, KDF cost, salt, approximate size (padding to 1 KiB multiples hides small differences).
- Residual: file plus a found recovery sheet (the secret) leaves only the sync password; a copy kept by the provider stays guessable offline forever; changing the sync password does not change old copies ([docs/sync.md](sync.md)).

### A4. Someone with the cloud account (can read, replace, delete, roll back, add conflicted copies)
- Cannot read (A3) and cannot forge a file without the master key (AEAD over header and body).
- Can delete or corrupt it: reported, never silently overwritten; only a broken or missing file may be recreated ([ADR-0020](adr/0020-device-password-before-changing-sync.md)).
- Can roll back to an older valid file: the device notices `revision < highest_revision` and tells the user (`sync_ops.rs` `absorb`), but still merges it (F-16). The merge rules keep newer local records and tombstones, so a rolled-back file does not remove newer local work, but the user is only warned, not stopped. A freshly joining device cannot know (documented).
- Can restore the old password lock: detected and reported on the device that changed the password (`check_lock`).
- Can read old versions after a password change: documented, needs a new master key after a leak (not built, [ADR-0018](adr/0018-sync-keys-secrets-and-merge-rules.md)).

### A5. Malware on the same machine
- Same OS user on desktop: can read `vault.mfa` (ciphertext), can read process memory, log keys, read the clipboard, take screenshots, and drive the UI. Nothing in the app stops this and it cannot, in general. In-memory seeds are zeroized on drop so they are not left behind longer than needed; the master password typed in the WebView exists as JS strings that cannot be wiped (F-05, F-12).
- Another app on Android: app data is private to the app (`allowBackup=false`, `AndroidManifest.xml:18`); `FLAG_SECURE` is set in `MainActivity.onCreate`, so screenshots, screen recording and the recents thumbnail are blocked. The clipboard is world-readable to the foreground app and to clipboard managers (F-06). The vault key travels as base64 inside the app process between the Kotlin plugin and Rust and never goes through the WebView (`keystore.rs` uses `run_mobile_plugin`); it lives briefly in JVM `String`s that cannot be wiped (F-09).
- Rooted device or debugger: out of scope.

### A6. A malicious sync file (or vault file, import file, QR image)
- Parsing is bounds-checked before any key use: magic, version, algorithm ids, length checks, 64 MiB cap (`sync_file.rs` `parse`, `container.rs` `parse`, `mfa-sync/src/file.rs` read capped at limit + 1, Android reads with a limit in `DocumentsPlugin.readUpTo`). `array_at` slices are only reached after the length check. No `unwrap` or `expect` on file-derived data in non-test code (checked with a scan of `core/` and `app/src-tauri/src/`; remaining `expect`s are on internal invariants such as HMAC key length and schema-resolved parameters).
- KDF cost in an untrusted header is clamped to floor and ceiling, but the ceiling (1 GiB) is above anything the app writes (256 MiB), so a hostile file picked for joining can make a phone allocate 1 GiB (F-04).
- Payload is CBOR via `ciborium` after authentication (so only a holder of the master key can craft it); unknown fields are preserved, newer versions refused, trailing bytes rejected. A device that holds the key can still send entries that exercise merge code; not fuzzed.
- Import: size caps (5 MiB import, 16 zip entries, capped decompression, 2048-byte `otpauth` links, 10 MiB images checked by header against 8192 per side, 25 M pixels and a 128 MiB PNG limit, item count limit of 5000) in `mfa-formats` ([ADR-0013](adr/0013-qr-image-decoding.md), [ADR-0014](adr/0014-password-protected-zip-import.md)). The parsers were read in full on 2026-12-20: slicing uses `split_at_checked`, the protobuf reader has no recursion and bounded varints, JSON uses `serde_json`'s depth limit, and no `unwrap`, `expect` or `panic!` sits on input-derived data (F-22 lists three small points). Not fuzzed.
- Joining a hostile file: the user sees a preview of what would change before anything is merged (`SyncJoinPreview`), but the user must tell the app the file is theirs.

### A7. Shoulder surfer
- Seeds and codes are hidden by default; a revealed seed hides itself after 30 s (`RevealSecret.tsx`); password boxes have an eye toggle and no desktop context menu ([ADR-0023](adr/0023-no-menu-on-desktop-password-boxes.md)). `FLAG_SECURE` on Android. No screen-capture exclusion on desktop (F-11).

### A8. Supply-chain attacker (dependencies, CI, build)
- Mitigations: committed lockfiles (`core/Cargo.lock`, `app/src-tauri/Cargo.lock`, `app/pnpm-lock.yaml`); `pnpm install --frozen-lockfile` in CI; `cargo deny` for advisories, licences, bans, sources (`deny.toml`: crates.io only, no git sources, wildcards denied); `pnpm audit --prod --audit-level high` blocking; CI token is read-only (`permissions: contents: read`); `unsafe_code = "forbid"` in the core workspace (`core/Cargo.toml`). Crypto dependencies are the RustCrypto crates (`argon2`, `chacha20poly1305`, `hmac`, `sha2`, `zeroize`). On 2026-12-20 both `cargo deny` runs and `pnpm audit --prod` were clean; no advisory is ignored since 2027-01-02.
- Gaps: the Windows installer is still unsigned (a cost decision, see [release.md](release.md)); the release profile hardening and `freezePrototype` are set but not confirmed on a built binary (F-15).
- Note: `tauri` links `reqwest` (via `cargo tree -i reqwest`). The app's own network code is one guarded path, the opt-in desktop website-icon fetch ([ADR-0057](adr/0057-account-icons.md), `ipc/favicon.rs`, desktop builds only): per press it parses the stored website (http/https, a host, no userinfo), resolves DNS on a blocking task, keeps only public addresses and pins those for the connection (`resolve_to_addrs`, so rebinding and proxy detours cannot pass the guard), follows no system proxy, re-checks each redirect by hand (at most 3 hops), accepts `image/*` only, reads the body against a running 1 MiB cap, and gives up after 20 s (10 s to connect). Mobile builds contain no fetch code at all. The second network path is the desktop update check ([ADR-0056](adr/0056-opt-in-update-check.md), `ipc/updates.rs`): at every start unless turned off, one GET of the project's release list at a fixed address, no redirects, a size and time cap; only a version number is kept and nothing is downloaded. The WebView still has no connections of its own: the CSP forbids page connections other than IPC.

## What the code does about seeds and logs (checked)

- Seeds reach the UI only in: `RevealedSecret` (behind the password; `ipc/dto.rs`), the user-typed `secret_base32` in `NewEntryRequest` and `EntryChangesRequest`, and `RevealedSyncSecret`. A source-level test (`ipc/no_secrets.rs` `only_the_designated_types_have_a_seed_field`) fails if another DTO grows a field named secret or seed, or a byte vector; another test serialises entry lists and checks no encoding of the seed appears.
- Seeds also pass through the WebView as opaque input the user supplies: typed text, QR or screenshot images, and import files (`ImportScreen.tsx`, `ImageStep.tsx`, `CameraStep.tsx`), sent to Rust as base64. This is inherent to adding accounts; it means a seed can sit in the WebView heap until garbage collection.
- No logging crates are used. The only output macros in non-test code are two `eprintln!` of OS error text on Windows (`browser_shortcuts.rs:12`, `text_menu.rs:21`); `println!` appears only in an integration test that reads a sample file. No `dbg!`, no panic hook, no `console.*` in `app/src`.
- `Debug` on `Secret`, `OpenedVault`, `SyncSecret`, `SyncHeader`, `SyncState`, `ProviderConfig` and `EntryId` is hand-written and redacts. Types that derive `Debug` and contain a `Secret` (`Entry`, `VaultData`) therefore print `Secret(<redacted>)`. `OpenedSyncFile` derives `Debug` over the redacting `SyncHeader` and `VaultData`.
- IPC errors are an enum of codes; the only free text is built from fixed phrases for input problems, `ProviderError` text (which may name paths) is deliberately dropped (`ipc/error.rs`). One path passes `SyncError::to_string()` as the message (`error.rs`, `From<SyncError>`); the variants are fixed texts, not input.
- Zeroize is used for the vault key, KEK, decrypted bodies, padded buffers, the decoded CBOR tree (`WipedOnDrop`), base32 seed text, and most password parameters in Tauri commands; four commands do not wrap the master password (F-05).
- Constant-time comparison: password and key checks are AEAD tag verifications inside the cipher crate; `Secret::eq` is hand-written constant time; there is no other secret comparison in the code.

## Platform surface (checked)

- Tauri: CSP in `tauri.conf.json` allows only `'self'` for scripts and styles, `data:` images, IPC for connections, no objects, no framing, no form posts; `devCsp` (looser, adds the Vite dev server) applies only to `tauri dev`. The only capability file (`capabilities/default.json`) lists the app's own commands for the `main` window and no plugin permission, so the page cannot call `plugin:opener`; the opener is used from Rust for one fixed address (`commands.rs` `open_project_page`, [ADR-0033](adr/0033-opening-the-project-link.md)). A test checks that capability list, `build.rs` and `lib.rs` agree (`ipc/registration.rs`). `Cargo.toml` enables no `devtools` feature, so release builds have no devtools; not confirmed on a built binary. `freezePrototype` is not set and there is no `[profile.release]` hardening (F-15).
- Android manifest: `allowBackup=false` and no explicit data-extraction rules (F-10); `usesCleartextTraffic` false in release, true only in debug; one exported component (the launcher activity); `FileProvider` is `exported=false` but its path file covers all of external storage and the cache (F-07). `INTERNET` is declared only in the debug manifest, not in the release one (the F-02 fix); `CAMERA` is declared and optional (`uses-feature required=false`). `FLAG_SECURE` is set before `super.onCreate`. Keystore key: AES-256-GCM, user authentication required per use (`setUserAuthenticationParameters(0, BIOMETRIC_STRONG)` on Android 11+, per-use crypto-object authentication below), invalidated on biometric enrolment, IV generated by the Keystore, wrap file in the app's private `filesDir`. The vault key never reaches JavaScript. Hardware-backed or StrongBox storage is not required or checked (F-09).
- Android documents plugin: sync file read and write only through the Rust side; addresses are not exposed to the page (`DocumentsPlugin.kt`, `documents.rs`). Writes are not atomic and are read back to verify (ADR-0029, ADR-0040).
- Desktop file handling: writes go to a temporary file, are synced and renamed (`mfa-storage/src/lib.rs`); mode 0600 on Unix only (F-08).
- Clipboard: copy then clear after a user setting (default 30 s) from JS (`clipboard.ts`); no clear on lock, no sensitive-content flag (F-06).

## Residual risks the project accepts by design

- A forgotten master password loses the vault ([ADR-0003](adr/0003-security-model.md)).
- A weak password is crackable offline from a stolen file; the strength rule is the main defence.
- Sync providers keep old versions; a leak needs a new master key, which is not in the app yet ([docs/sync.md](sync.md)).
- Malware with the user's rights on the same machine is not defended against.
- With the icon-fetch setting on (desktop, off by default, [ADR-0057](adr/0057-account-icons.md)), the website visited learns of the request like any visitor's; nothing about the account or the vault is sent. Phones never fetch.
- A short departure to a phone's file picker or a password manager does not lock the vault (ADR-0017, ADR-0028 proposed).

## Gaps

See TASK-0013 for the numbered list (F-01 to F-23) with severity, location and fix, and for what remains open and why. Line numbers were re-checked on 2026-12-20 against commit `cfb201b`.

## Changes since the first review (2026-12-20)
Fixed: CI actions pinned and Dependabot (F-01, F-13); no `INTERNET` permission in release builds (F-02); old-format vault copies removed when the password changes (F-03, ADR-0045); lower ceilings for key-derivation cost in untrusted headers (F-04); passwords wiped in every command (F-05); the camera photo folder is the only shared path and its photos are deleted at start (F-07); no cloud backup or device transfer (F-10); vault size checked before reading and a private data folder on Unix (F-08); release profile, `freezePrototype` and keep rules for the Kotlin plugins (F-15, F-23); the window is excluded from screen capture on Windows in release builds (F-11); tests for a rolled-back sync file (F-16); the release pipeline builds, signs and publishes every release from a tagged commit, with the SBOM and the third-party notices attached (F-21, F-23); encrypted export files are vault files and go through the same bounds-checked parse as imports (TASK-0078, [ADR-0052](adr/0052-export-file.md)).

Accepted: no lockout after wrong device passwords (F-17): a wrong password costs one key derivation, the idle lock and the Keystore key guard a stolen unlocked phone, and an attacker with the file works offline anyway.

Added since (2027-01-01, [ADR-0057](adr/0057-account-icons.md)): account and folder icons, by upload everywhere and, on desktop only and only when the user turns the setting on and presses the button, by fetching the entry's own website's icon through the guarded path described under A8. Android release builds still carry no `INTERNET` permission (F-02 stands), so phones never fetch; an icon seen on one device reaches the others through sync.

## Dependency audit exceptions
`pnpm audit --prod` and `cargo deny` are clean and `deny.toml` ignores no advisory (2027-01-02). The `minimatch` findings (F-18) went with the `shadcn` tooling package, `glib` and `proc-macro-error` with the move to the Tauri 3 alpha, and the `zbus` crates with the link-opener plugin ([ADR-0060](adr/0060-tauri-3-alpha.md)). Running on a pre-release of Tauri is itself an accepted risk.

`windows-core` (Dependabot, 0.62.2 → 0.101.0): the app depends on it directly (`browser_shortcuts.rs`, `text_menu.rs`) against webview2-com's `ICoreWebView2Controller`. A lone bump does not compile: webview2-com 0.39, tao 0.37 and windows 0.62 all exclude 0.101, so the tree carries two `windows-core` versions and the app's code fails with trait mismatches (E0277, E0599). Staying at 0.62 is not an advisory exception — `cargo deny` reports nothing for it — it is a coordination constraint: the bump lands only with a Tauri/wry/webview2-com upgrade that moves the whole chain together. Revisit when Tauri ships a release whose webview2-com takes `windows-core` 0.101.

## Updating in place (ADR-0061, computers only)
The app downloads and runs a package only after the user agrees, only from the project's own
release of that version, and only if it carries the update key's signature for that version. The
release list, notes and manifest are not signed: notes are shown as plain text. Remaining risk:
someone holding the private key who can also publish a release can run code on users' computers.
The key is a secret of the `release` environment; the signing job runs only the Tauri CLI's signer,
installed at a pinned version without install scripts.
