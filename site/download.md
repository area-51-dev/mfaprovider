---
layout: default
title: Download
description: Download MFA Provider for Windows, Linux and Android.
---

All downloads are on the project's [releases page](https://github.com/area-51-dev/mfaprovider/releases) on GitHub. Each release lists its files and a `SHA256SUMS.txt`.

<div class="buttons">
  <a class="button" href="https://github.com/area-51-dev/mfaprovider/releases">Releases</a>
</div>

> **The newest release may be marked "Pre-release".** Beta releases carry that mark and are hidden from the "Latest release" link; this page lists all of them.
{: .note }

## Check the download
Every release carries `SHA256SUMS.txt`. Compare the checksum of the file you downloaded with its line in that file.

- Windows (PowerShell): `Get-FileHash .\the-file.exe -Algorithm SHA256`
- Linux: `sha256sum the-file`

The checksum shows that the file arrived whole. It is published next to the file, so it proves little about who made it: the Android file is signed with the project's key, the Windows files are not signed yet (see below).

## Windows
Download the installer (`.exe`, or the `.msi`) and run it.

> **Windows will warn you.** The installers are **not code-signed yet**, so Microsoft SmartScreen shows "Windows protected your PC". Press **More info**, then **Run anyway**, only if you got the file from the releases page above and its checksum matches. Signing needs a paid certificate, which the project does not have yet.
{: .warning }

Your accounts are stored in `%APPDATA%\dev.area51.mfaprovider`.

## Android
Download the `.apk` file on the phone. Android asks you to allow your browser (or files app) to **install unknown apps**; allow it for that app, open the file and install. The file is signed with the project's own key, so a later version installs over it as an update. Check that the installed app is called "MFA Provider".

Install it in the phone's main profile, not in a work profile or a private space.

The app asks for the camera only to scan QR codes. It has no network permission at all.

## Linux
> **The Linux version is a preview.** It is built on a pre-release of Tauri 3, and has had less testing than the Windows and Android versions. Keep another way to sign in to your accounts.
{: .warning }

Pick the file for your system from the release:

| System | File | Install |
|---|---|---|
| Debian, Ubuntu | `.deb` | `sudo apt install ./the-file.deb` |
| Fedora | `.rpm` | `sudo dnf install ./the-file.rpm` |
| Any | `.AppImage` | `chmod +x the-file.AppImage`, then run it |

## Google Play
Not there yet. When it is, this page will say so.

## Updating
There is no automatic update yet. When a new version is released, download and install it the same way; your accounts stay in place. After an update the app shows a short **what's new** dialog; you can turn that off in **Settings → Show update notices**, and every version's notes stay under **About**.
