---
layout: default
title: Get started
description: Create your vault, add your first account and learn the main screen.
---

## 1. Create your vault
The first time you open the app it asks you to create a **vault**: the encrypted file that will hold your accounts on this device.

Choose a **device password**.
- At least 8 characters, and rated at least "Fair" by the strength meter under the box. A short or common password is refused.
- Use something long that you use nowhere else, such as a few unrelated words. Whoever copies the vault file can try passwords on their own computer, and the password is the only thing that slows them down.
- **There is no way to recover a forgotten device password.** The project does not have it, and nobody can reset it for you. Keep it in a password manager.

Each device has its own vault and its own password; they do not have to match.

## 2. Add your first account
Press **Add account** and choose how:
- **Scan a QR code with the camera.** The usual way: in the service's security settings, choose to set up an authenticator app, and scan the code it shows.
- **From an image.** If the QR code is a screenshot or a photo, choose the PNG or JPEG file.
- **Paste a link.** Some services offer an `otpauth://` link next to the QR code.
- **Enter the details yourself.** Type the account name, the issuer and the secret key the service shows as text.

The app shows what it found before it saves anything. More about this, and about bringing accounts from another app, is on the [Accounts](/accounts/) page.

Then enter the six-digit code the app shows into the service to finish turning it on, and **keep the recovery codes the service gives you**.

## 3. Use it
The main screen lists your accounts with their current codes and a countdown. Press a code to copy it; the app empties the clipboard after 30 seconds (you can change that in **Settings**). Use the search box to find an account and folders to keep them tidy.

Right-click an account (on a phone, press and hold) for its menu: **Copy code**, **Show code** or **Hide code**, **Next code** (for counter-based accounts), **Move out of folder**, **Select**, **Edit**, **Show secret key** (asks for your device password again) and **Delete**. The pencil button on a card also opens **Edit**.

The side menu (the **Menu** button) holds **Import**, **Export**, **Sync**, **History**, **Settings** and **About**; **Add account** and the lock button sit above the list.

## 4. Locking
The vault locks by itself after 5 minutes without use (change it in **Settings**, **Lock automatically after**), when you press **Lock now**, and on a phone when the app leaves the screen. Unlock it with the device password.

On Android you can also unlock with your **fingerprint or face**: turn it on in **Settings**, **Unlock with fingerprint or face**. The app still asks for the password again every so many days (1, 7, 14, 30 or 90; you choose), and whenever the phone's fingerprints change.

## 5. Settings worth a look
- **Lock automatically after:** how long the app waits before locking.
- **Clear copied codes after:** how long a copied code stays on the clipboard.
- **Hide codes until I press Show:** keeps codes off the screen until you ask.
- **Show update notices after an update:** the what's-new dialog after an update; the notes stay under **About** either way.
- **Change device password:** asks for the current password first. Changing it also removes older copies of the vault that the app made when it updated its file format.

## 6. Before you rely on it
Add the same accounts to a second place until you trust the app: a second device through [sync](/sync/), an **encrypted export** of the vault (**Menu → Export**, sealed with a password you choose at export time and imported back on any device or app copy), or your recovery codes.
