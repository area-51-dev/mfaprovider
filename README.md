# mfa-provider

Open-source, free-to-use authenticator (TOTP / HOTP / Steam Guard) for Windows, Linux and Android, with a Rust core and a Tauri 2 + React UI. Licensed AGPL-3.0-or-later.

Status: in development; the first official beta (0.14.0) is out as a pre-release. A security review is written up in [docs/threat-model.md](docs/threat-model.md). Sync works between a Windows PC and an Android phone through files in a cloud folder, but has had little real-world testing. Architecture and decisions: [docs/adr/](docs/adr/README.md). Current work: [docs/tasks/open/](docs/tasks/open/).

## What it does
- Codes: TOTP, HOTP and Steam Guard; add by QR code (camera or image), link or by hand; import from other apps.
- Vault: one encrypted file per device, opened with a device password (or fingerprint on Android). Accounts can be put in folders, which can be merged and sorted. The whole vault exports to one encrypted file and imports back on any device or app copy.
- Sync: no server. Devices share an **encrypted sync file** that your own cloud app (OneDrive, Google Drive, Syncthing, ...) carries. You can have several sync targets; each account or folder is either synced through one of them or kept on this device only. See [docs/sync.md](docs/sync.md).
  - Runs by itself while the vault is unlocked, and on demand with "Sync now" or by pulling down the list (phone).
  - Shows the state of each sync (last sync, problems, whether the cloud app has uploaded the file) and which app keeps the file.
  - Conflicts from sync and from imports are gathered in one notice that says which side each item came from.
  - Marks accounts that produce the same code on their cards, shows the whole group, and lets you tick and delete the older copies; folders that share a name merge in one go.
- History: a per-device list of what happened (accounts added, edited or deleted, what each sync brought in and sent, failures with the reason), kept inside the encrypted vault, 500 events at most, clearable.
- Messages are coloured and bordered by tone (info, success, warning, error).

## Layout
| Path | Purpose |
|------|---------|
| `core/` | Rust workspace: domain, crypto and vault (no I/O); file storage, import formats and sync storage |
| `app/` | React + TypeScript + Tailwind + shadcn/ui, and the Tauri shell in `app/src-tauri` |
| `docs/` | ADRs, tasks, session notes, ideas |

## Prerequisites
- Rust (stable, via rustup) — on Windows also Visual Studio Build Tools with the "Desktop development with C++" workload
- Node 24+ and pnpm 10+
- Linux only: the Tauri system libraries ([Tauri prerequisites](https://v2.tauri.app/start/prerequisites/))

## Build and test
```
# Rust core
cd core
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# UI
cd app
pnpm install
pnpm lint
pnpm typecheck
pnpm test

# Desktop app
pnpm tauri dev                          # run
pnpm tauri build --no-bundle --debug    # build without installers
```

Android: see [docs/android.md](docs/android.md). Sync: [docs/sync.md](docs/sync.md).

Before a commit that will be pushed, run `scripts/check.sh`: it runs everything CI runs, on the newest stable Rust. `scripts/ci-status.sh` shows the latest CI runs and which step failed. CI also runs weekly, so new security advisories show up without a push.

Dependency policy (run by `scripts/check.sh` and CI): `cargo deny --manifest-path core/Cargo.toml check` and `cargo deny --manifest-path app/src-tauri/Cargo.toml check` (config: `deny.toml`); `pnpm audit` for the UI.

## Contributing
See [CONTRIBUTING.md](CONTRIBUTING.md). Commits are signed off (DCO).
