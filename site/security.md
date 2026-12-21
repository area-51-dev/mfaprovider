---
layout: default
title: Security
description: What MFA Provider protects, against whom, and what it cannot do.
---

An authenticator holds the keys to your other accounts, so this page says plainly what the app does and does not protect.

## How your accounts are stored

- All accounts live in one **encrypted vault file** on your device. The seeds behind your codes are never stored anywhere else in readable form.
- The vault is encrypted with XChaCha20-Poly1305. Its key is wrapped by a key derived from your **device password** with Argon2id, tuned on your device to take about half a second.
- The device password is never stored, not even as a hash. Without it, a stolen vault file can only be attacked by guessing, so choose a long password.
- On Android the vault can also be unlocked with your fingerprint. That uses a key held by the Android Keystore.

## What the app does for you

- Hides codes and seeds until you ask. A revealed seed hides itself after 30 seconds.
- Locks after inactivity (5 minutes by default), when you minimise the window, and when the Android app goes to the background.
- Clears a copied code from the clipboard after 30 seconds.
- On Android, blocks screenshots, screen recording and the recent-apps preview.
- Makes no network connections of its own. There is no server, no analytics and no crash reporting.

## What it cannot do

- **Malware running as you** on the same computer can read memory, the clipboard and the screen while the vault is unlocked. No authenticator can prevent that. Keep your system updated.
- **A rooted phone or a debugger** is out of scope.
- **Someone who knows your device password and has your vault file** can open it.
- Codes are only as safe as the place you paste them. A phishing page that asks for your code can still use it.

## Sync

If you turn sync on, the shared file is encrypted with a key locked by your **sync password** and a **sync secret** that never goes into the file. Whoever holds only the file, including your cloud provider, cannot read it. Details: [Sync]({{ '/sync/' | relative_url }}).

## Review status

The design, code and release process have been reviewed in three passes by the project itself. The findings, fixes and the ones deliberately accepted are public. This is **not** an independent third-party audit.

- [Threat model](https://github.com/area-51-dev/mfaprovider/blob/main/docs/threat-model.md)
- [Security policy](https://github.com/area-51-dev/mfaprovider/blob/main/SECURITY.md)

## Releases

Every release is built by a public pipeline from a tagged commit on `main` with passing tests and dependency audits. Each release carries a list of its third-party components (SBOM) and the app lists third-party licences under About. The Android package is signed with the project's own key, and the Windows installer is **not yet code-signed**, so Windows SmartScreen may warn on first run.

## Report a vulnerability

Please do not open a public issue. Use [private vulnerability reporting](https://github.com/area-51-dev/mfaprovider/security/advisories/new) on GitHub.
