---
layout: default
title: For developers
description: Architecture, decisions, building and contributing.
---

MFA Provider is open source. The repository is [area-51-dev/mfaprovider](https://github.com/area-51-dev/mfaprovider).

## Architecture

- **Core** (Rust workspace in `core/`): `mfa-core` (codes, vault, sync file), `mfa-storage`, `mfa-formats` (import), `mfa-sync`. The core knows nothing about the UI or storage.
- **Shell** (`app/src-tauri`): a Tauri 2 app that exposes the core through typed commands, on Windows, Linux and Android.
- **UI** (`app/src`): React and TypeScript, tested with vitest.

## Documents

- [Architecture decisions (ADRs)](https://github.com/area-51-dev/mfaprovider/tree/main/docs/adr): each non-trivial decision, with status.
- [Threat model](https://github.com/area-51-dev/mfaprovider/blob/main/docs/threat-model.md) and review findings.
- [Sync design](https://github.com/area-51-dev/mfaprovider/blob/main/docs/sync.md).
- [Release process](https://github.com/area-51-dev/mfaprovider/blob/main/docs/release.md).
- [Changelog](https://github.com/area-51-dev/mfaprovider/blob/main/CHANGELOG.md).

## Build and test

`scripts/check.sh` runs the same checks as CI: formatting, lints, Rust and UI tests, dependency audits, licence and notices checks. Run it before any commit you intend to push.

## Contributing

Open an issue to discuss a change first. Every behaviour needs a test, every non-trivial decision an ADR, and secrets must never be logged or written outside the encrypted vault. Report vulnerabilities privately, see [Security]({{ '/security/' | relative_url }}).
