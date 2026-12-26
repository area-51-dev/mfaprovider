---
layout: default
title: Privacy policy
description: MFA Provider collects nothing. Your data stays on your devices.
---

*Last updated: 2026-12-26*

MFA Provider is an authenticator app. It is built so that the people who make it never receive your data.

## What we collect

**Nothing.** There is no account, no server run by us, no analytics, no advertising and no crash reporting. We cannot see your accounts, your codes or that you use the app.

## What is stored, and where

- **Your accounts** are stored in an encrypted vault file on your own device. They are never sent to us.
- **Your app settings** (lock timing, clipboard delay, notice preferences) are stored in the app's own local storage on the device, outside the vault and outside any sync; they hold nothing about your accounts.
- **Your device password** is not stored anywhere.
- **Backups:** the Android app opts out of cloud backup, so your vault is not copied to Google's backup.

## Permissions

- **Camera** (Android): only to scan a QR code when you add an account or join sync. Images are processed on the device and not kept or sent anywhere.
- **Fingerprint / biometrics** (Android): only to unlock the vault. The app never receives your fingerprint, only a yes or no from Android.
- The Android app **does not request the internet permission.**

## Sync (optional)

If you turn on sync, the app writes an encrypted file to a folder you choose. Your own cloud app (for example OneDrive or Google Drive) may upload that file under that provider's terms. The file is encrypted and we have no access to it or to your provider account.

## Clipboard

When you copy a code, it is placed on the system clipboard and cleared after 30 seconds. Other apps or clipboard managers on your device may be able to read the clipboard while it is there.

## Children

The app is not directed at children and collects no personal information from anyone.

## Changes

If this policy changes, the new text and date will be published here, and the history is visible in the [public repository](https://github.com/area-51-dev/mfaprovider/commits/main/site/privacy.md).

## Contact

Questions about privacy: open an [issue](https://github.com/area-51-dev/mfaprovider/issues) on GitHub. For security problems use [private vulnerability reporting](https://github.com/area-51-dev/mfaprovider/security/advisories/new).
