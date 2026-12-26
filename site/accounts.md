---
layout: default
title: Accounts
description: Adding, importing, organising and removing accounts in MFA Provider.
---

## Adding an account
Press **Add account**. The app reads what you give it, shows the account (or accounts) it found, and saves only when you confirm.

| Way | When to use it |
|---|---|
| **Scan a QR code with the camera** | The service shows a QR code on screen. Hold the camera to it. |
| **From an image** | You have the QR code as a PNG or JPEG file, for example a screenshot. |
| **Paste a link** | The service gives an `otpauth://` link, or you have a Google Authenticator export link (`otpauth-migration://`). |
| **Enter details manually** | You have only the secret key as text. Choose the type, then give the issuer, the account name and the secret key. Tags, notes and a folder are optional. |

If one QR code or link holds several accounts (an export from another app does), the app asks which to add.

## Types of code
- **Time-based (TOTP):** the common kind; a new code every 30 seconds.
- **Counter-based (HOTP):** a code that changes when you ask for the next one. Use **Next code** in the account's menu.
- **Steam Guard:** the five-letter codes used by Steam.

## Bringing accounts from another app
Open **Import** in the menu and choose the kind of file:
- **Google Authenticator export** (the `otpauth-migration://` links its **Export accounts** function makes).
- **FreeOTP backup (JSON).**
- **A text file of `otpauth://` links**, one per line (WinAuth and several other apps can produce one).

A ZIP file that holds one of these can be imported too; the app asks for its password if the ZIP is protected. An **MFA Provider export file** (`.mfaexport`, see below) is imported here as well, after its export password. The app shows what would happen (new accounts, accounts already present, anything it cannot read) and changes nothing until you confirm. Files up to 5 MB are accepted.

An import file from another app contains every secret in the clear. Delete it afterwards, and do not keep it in a cloud folder.

## Moving or backing up your vault
**Menu → Export** writes the whole vault — accounts, and optionally the folders — into one **encrypted export file** (`.mfaexport`). You choose a password for it at export time; the file is sealed before it reaches the disk, and the bytes never pass through the app's window. Import it back (**Menu → Import**) on any device or app copy: it is the way to move from one app build to another, or to keep a sealed copy of your vault outside the device. As with any secret-bearing file, delete the export after you have imported it, or keep it somewhere safe.

## Organising
- **Folders:** make folders for groups of accounts, put accounts into them (move them, or drag them on a computer), merge folders and sort them. Searching reaches into folders. Folders that share a name under the same parent can be merged in one go: the merge screen shows them all, and one merge leaves one folder.
- **Select:** choose several accounts to move or delete together.
- **Duplicates:** accounts that produce the same code are marked on their card, and the mark shows every account that holds that code; the comparison merges each account's stored settings with the defaults, so an account that leaves a setting out matches one that stores it explicitly. A closed notice ("Some items appear more than once") lists the groups and lets you tick the older copies and delete them.
- **History:** the menu's **History** lists what happened on this device (accounts added, edited or deleted, what each sync brought in and sent, failures and their reasons). It is kept inside the encrypted vault, holds the last 500 events, and you can clear it.

## Seeing a secret key
**Show secret key** in an account's menu displays the secret again, after you type your device password. It is shown for 30 seconds. Use it to set the same account up in another app.

## Removing an account
**Delete** in the account's menu asks you to confirm. Deleting here does not turn off two-step verification at the service: do that **first** in the service's settings, or you may lock yourself out of it.
