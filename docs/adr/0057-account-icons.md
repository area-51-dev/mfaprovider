# ADR-0057: Account and folder icons: uploads, and an opt-in desktop fetch of the site's own favicon

- Status: accepted (2027-01-01, by the user)
- Date: 2026-12-30
- Related tasks: TASK-0088

## Context
The user wants icons on the accounts (GitHub, WRK, …) and on folders, and suggested either uploading an icon or letting the app load one from the net — "maybe if we know the URLs of the sites, we can fetch their favicons?". Folders already choose a name from a bundled icon set; accounts have nothing. Fetching from the net collides with the posture in three ways:

- Android release builds carry no `INTERNET` permission (the threat model's F-02 fix), so an in-app fetch cannot work there at all; a settings toggle cannot grant the permission after install (the same wall ADR-0056 hits).
- A URL assembled from entry text the user (or an import file) supplies is a server-side request surface: an unchecked fetch would follow the URL anywhere, loopback and link-local included.
- The app's privacy promise is "no server, no network of its own"; any fetch changes that, so it must be opted into and written down.

The user's phrasing — fetch the site's own favicon when the site's URL is known — avoids third-party favicon services entirely: the party asked is the service the account is for, which already knows about the account.

## Options considered
1. Bundled named set only, like folders have today: matched on the issuer, chosen by hand. No new surfaces; coverage limited to the bundled names; a build-time asset list to maintain.
2. Uploads only (accounts and folders): full coverage, no network, nothing to maintain; but every icon is work the person does by hand.
3. Option 2 plus an opt-in, desktop-only fetch of the entry's own site favicon: the entry grows an optional website URL; with the setting on, the Rust side fetches the site's favicon and stores the result in the vault; phones never fetch but receive the icon through sync. The fetch is guarded: http/https only, public addresses only (loopback, link-local and private ranges refused after DNS), image content only, a size cap and a timeout.
4. Option 3 with `INTERNET` back in the release Android manifest: undoes F-02 so the phone can fetch too; the phone then phones home for icons whether or not the setting pleases.

## Decision
Proposed: option 3. Uploads cover accounts and folders (a PNG or JPEG, box-downscaled to at most 64×64, re-encoded as PNG, stored as an optional encrypted vault field, at most one icon per item). On top, an opt-in setting — off by default, desktop only — fetches the favicon of the entry's own website URL when the entry has one and no icon yet; the fetched icon is stored in the vault like an upload, and sync carries it to the phones, which never fetch. A bundled set is not built: with uploads and the fetch, coverage is the person's choice, and the repo carries no third-party marks to maintain. Option 4 is refused: one convenience is not worth the permission.

## Consequences
- The vault grows optional fields: `icon_image` on entries and folders, `website` on entries (the entry's existing optional text `icon`, a named-icon surface nothing sets today, stays as it is); added without a version bump like `placements`, carried by export and sync, with caps (8 MiB and 2048 px per side going in, 64 KiB and 64 × 64 pixels stored) and a PNG-only check on read.
- Desktop gains its first network code path, bounded to one guard-checked fetch per request and one setting; the threat model's network section and the privacy page are updated when this is accepted and built.
- The fetch is desktop-only, so an icon first seen on a desktop reaches a phone only through sync; on a phone the icon is an upload or nothing. This asymmetry is accepted and said in the UI.
- Follow-up: TASK-0089's tree view shows the icons too.