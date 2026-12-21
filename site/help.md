---
layout: default
title: Help
description: Answers to common problems and questions.
---

## I lost my phone or my PC

- **If sync was on:** install the app on a new device, choose to join sync, and enter the sync file, sync password and sync secret (from your recovery sheet). Your accounts come back.
- **If sync was off:** the accounts exist only in that device's vault. Without a copy, use each service's own recovery (backup codes, recovery email) to set up a new authenticator.
- **Lost phone, still have the sync secret?** Change your passwords at the services that matter most first, then set the app up again.

Keep your **backup codes** from each service somewhere safe. They are the way back in when every device is gone.

## I forgot my device password

It cannot be recovered or reset. The app never stores it. If you use sync on another device, join sync on a fresh install. Otherwise use each service's recovery options.

## My codes are wrong

Codes depend on the clock. Check that your device's date, time and time zone are set automatically. A clock that is even a minute off gives rejected codes.

## The code is right but the service rejects it

Codes change every 30 seconds (some services use other periods). Wait for the next code. If it keeps failing, remove the account at the service and add it again with a new QR code.

## Windows warns about an unknown publisher

The installer is not yet code-signed. Check that you downloaded it from the [project's releases page](https://github.com/area-51-dev/mfaprovider/releases), then choose **More info → Run anyway**.

## Android will not install the app

Allow installs from your browser or file manager when asked, and install only in your main profile, not in a private space or work profile.

## The camera will not scan

Allow the camera permission, hold the code steady in good light, or use the image import or manual entry instead.

## Is there an export?

Not yet. Keep your services' own backup codes. Import from Google Authenticator, FreeOTP and plain `otpauth://` link lists is available. See [Accounts]({{ '/accounts/' | relative_url }}).

## Still stuck?

Search or open an [issue](https://github.com/area-51-dev/mfaprovider/issues). Never paste a seed, a code or a sync secret into an issue.
