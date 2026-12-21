---
layout: default
title: MFA Provider
---

# MFA Provider

<p class="lead">A free authenticator for the six-digit codes that protect your accounts. It runs on Windows, Linux and Android, keeps your accounts in an encrypted file on your own devices, and has no server and no account of its own.</p>

<div class="buttons">
  <a class="button" href="{{ '/download/' | relative_url }}">Download</a>
  <a class="button secondary" href="{{ '/getting-started/' | relative_url }}">Get started</a>
</div>

## What it does
- **Codes for your accounts:** time-based (TOTP), counter-based (HOTP) and Steam Guard codes. Add an account by scanning its QR code (with the camera or from an image), pasting a link or typing the details. Bring your accounts over from other authenticator apps.
- **Your data stays with you:** your accounts live in one encrypted file on each device. There is no mfa-provider server, no sign-up and no analytics. See the [privacy policy]({{ '/privacy/' | relative_url }}).
- **Sync without a server (optional):** your devices share one encrypted file that your own cloud app (OneDrive, Google Drive, Syncthing and others) carries between them. Add an account on your PC and it appears on your phone. See [Sync]({{ '/sync/' | relative_url }}).
- **Organised:** folders, search, and a warning when the same account has been added twice.
- **Open source:** the code is public under the AGPL-3.0-or-later, and the security design and its review are written down. See [Security]({{ '/security/' | relative_url }}).

## Before you start
> A second factor protects your accounts only if you can still get in when a device is lost. Keep the **recovery codes** that each service gives you when you turn on two-step verification, and read [what to do if you lose a device]({{ '/help/#i-lost-my-phone-or-my-pc' | relative_url }}).

The app is new (version 1.0). Sync in particular has had little use outside the project's own tests, so keep your recovery codes until you have lived with it for a while.
