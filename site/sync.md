---
layout: default
title: Sync
description: Keep your accounts the same on all your devices, without a server.
---

Sync is optional and **off until you turn it on**. With it, an account you add on one device appears on the others.

There is no mfa-provider server. Your devices share one **encrypted file** that your own cloud app (OneDrive, Google Drive, Syncthing or anything that carries a file between your devices) moves around. The cloud service only ever sees encrypted bytes.

Each device still keeps its own complete vault, so your codes work offline, and they survive the loss of the sync file.

## What you need to remember
| Name | What it is |
|---|---|
| **Device password** | Opens the vault on one device. Each device has its own. |
| **Sync password** | You choose it when you turn sync on: at least 12 characters, rated at least "Fair". Needed when a new device joins. |
| **Sync secret** | A random code the app makes. Needed, with the sync password, when a new device joins. Shown on a **recovery sheet** you save. |

A joined device stores the sync secret inside its own encrypted vault, so you do not type any of this every day. **Keep the recovery sheet and the sync password somewhere safe** (a password manager): they are what lets a new device join if every other device is gone.

## Turn it on (first device)
1. Menu, **Sync**, **Turn on sync…**. Choose where the sync file goes: a folder that your cloud app carries.
2. Give the sync a **name** such as "Personal" or "Work". The name is stored in the file in readable form, so put nothing private in it.
3. Choose a **sync password**. A long passphrase you use nowhere else is best.
4. The app shows the **sync secret**. Save the recovery sheet, tick the box that says you have, and press **Turn on sync**. Only then is the file written.

> **OneDrive on Android:** OneDrive does not offer "create a file" to other apps, so it is missing from the phone's list. Make an empty file called `mfa-provider.mfasync` in a OneDrive folder yourself (on your computer, for example), wait until it has synced, then press **Use an empty file I made…** and choose it.

## Add another device
You need the sync file, the sync secret and the sync password.
1. On the new device: **Sync**, **Turn on sync…**, **Join an existing sync file…**, and choose the sync file.
2. The app shows the name written in the file. Enter the **sync secret**, either typed from your recovery sheet or by scanning its QR code with the camera (on a device that has already joined: **Show sync secret…**, which asks for that device's password).
3. Enter the **sync password**.
4. Check the preview of what will be combined, then press **Join**.

The new device keeps its own device password and fingerprint unlock. Accounts that are the same on both sides are not doubled.

## What happens day to day
While the vault is unlocked, sync runs by itself: shortly after you change something, when you unlock or come back to the app, and every few minutes (1, 5, 15 or 30; you choose). You can also press **Sync now**, or pull down the list on a phone. Each sync target shows when it last synced, any problem, and whether your cloud app has uploaded the file yet.

Sync does not run while the vault is locked or while the app is in the background.

If two devices change the same account, the newer change wins. Deleting an account on one device deletes it on the others the next time they sync.

## More controls
- **Rename** a sync: every device takes the new name at its next sync.
- **Change sync password**.
- **Show sync secret…** on a device that has joined (asks for the device password).
- **Reconnect to file** when the file was deleted or renamed in your cloud folder.
- **Several syncs:** you can have more than one sync file; each account or folder is synced through one of them or kept on this device only.
- **Turn sync off** on a device removes it from the sync; the other devices keep working.

## What to know
- Sync has had little use outside the project's own tests. Keep your recovery codes for now.
- Cloud apps can keep old versions of the file or make "conflicted copies". The app merges safely if an older file comes back, but it does not look for conflicted copies for you.
- The sync secret is not saved anywhere in the cloud. If you lose the recovery sheet and every joined device, nobody, the project included, can open the sync file.

The long version, with the key design, is in the project's [sync documentation](https://github.com/area-51-dev/mfaprovider/blob/main/docs/sync.md).
