# TASK-0088: Icons on the accounts and folders themselves

- Status: open
- Created: 2026-12-30
- Updated: 2027-01-01
- Version: —
- Related ADRs: ADR-0057 (proposed)

## Goal
The user asked for icons on the items themselves ("like for example github, WRK, etc.") and chose: uploads, for accounts **and** folders, plus fetching the site's own favicon when the entry's URL is known ("maybe if we know the URLs of the sites, we can fetch their favicons?"). So: an uploaded image per account and per folder, an optional website URL on accounts, and an opt-in desktop-only fetch of that site's favicon, stored in the vault and carried to phones by sync. No bundled set (the user's answer left it out; ADR-0057 records why it is not built).

## Acceptance criteria
- [ ] An account or folder carries an optional icon: an uploaded PNG or JPEG, box-downscaled to at most 64×64, re-encoded as PNG, stored as an optional encrypted vault field; at most one icon per item; the vault size caps still apply.
- [ ] An account carries an optional website URL, set and cleared in its editor.
- [ ] An opt-in setting (off by default, desktop only) fetches the favicon of an account's website when it has one and no icon: http/https only, public addresses only after DNS (loopback, link-local and private ranges refused), image content only, a size cap and a timeout. The result is stored like an upload.
- [ ] Phones never fetch (no `INTERNET` in release builds); an icon fetched on a desktop reaches them through sync. The UI says so where the setting lives.
- [ ] Icons show on the account card, in search results and in the tree view (TASK-0089); folders show theirs beside the named icon set they already have.
- [ ] Export and sync carry icon and website like any other entry field (optional fields, no vault version bump, as `placements` was added).
- [ ] Tests for the downscale/encode limits against hostile images, the vault round trip, the fetch guards, and the screens; typecheck, lint and the suites pass.
- [ ] When ADR-0057 is accepted and this is built, the threat model's network section and the site's privacy page are updated in the same change.

## Decisions & notes (append-only, dated)
- 2026-12-30: Created from the user's request. Findings: `mfa-formats` already decodes PNG (`png`) and JPEG (`zune-jpeg`) and can encode, so an upload pipeline exists in pieces; the CSP allows `img-src 'self' data:`, so uploaded images render as data URIs offline; the vault has precedent for optional fields added without a version bump (`placements`).
- 2027-01-01: The user's answers: uploads for accounts and folders, and a fetch of the site's own favicon when the URL is known; no bundled set; the fetch is desktop-only and opt-in because Android release builds carry no `INTERNET` permission and a toggle cannot grant it after install. ADR-0057 rewritten to that shape (and renamed from `…-offline`); the SSRF guards (public addresses only) are the price of fetching a user-supplied URL.

## Progress log (append-only, dated)
- 2027-01-01: Scoped. Phases: (A) vault fields + image pipeline + IPC, (B) editors and screens, (C) the opt-in desktop fetch with its guards.
- 2027-01-01: Phase A design settled before coding. The entry's existing optional text `icon` (a named-icon surface nothing sets today) stays as it is; the uploaded image gets its own key `icon_image` on entries and folders, and `website` on entries, all optional and added without a version bump like `placements`. Caps: input to the pipeline at most 8 MiB and at most 2048 px per side (a declared-huge image with a small file is refused before decode), the stored PNG at most 64 KiB, enforced both when setting and when decoding so a hostile sync file cannot bloat a vault; at rest the field is always PNG, checked by signature on decode. The fields ride `EntryChanges`/`FolderChanges` with the `Some(None)`-removes pattern and the `clear_icon`/`clear_website` flag pattern over IPC, carried as base64 text; the image pipeline (`mfa-formats::icon`) box-downscales to fit 64×64 and re-encodes as PNG. History needs nothing: events are text lines. Phase A splits in two: A1 core and pipeline, A2 IPC fields, regenerated types and the TS test fixtures that build full `EntryView` literals.
- 2027-01-01: CI was red on the docs push (88e7de9): the dependency audit caught the new RUSTSEC-2026-0741 in `zvariant` (via `zbus`, Linux-only D-Bus path of tauri-plugin-opener) and a yanked `field-offset`. Lockfile updated to zvariant 5.15.3 / zbus 5.19.3 / field-offset 0.3.8, notices regenerated; `cargo deny` clean on both workspaces, pnpm audit clean. Committed as its own fix before Phase A work.

- 2027-01-01: Phase A1 done. `icon_image` on entries and folders and `website` on entries exist in the core with cleaning and caps (`MAX_ICON_BYTES`, `MAX_WEBSITE_CHARS`); the pipeline is `mfa-formats::icon` (PNG or JPEG in, box-downscaled to fit 64×64, PNG out; header checks before any allocation, the way `qr.rs` does it); the payload encodes and decodes the fields and refuses on read anything over the cap or not a PNG; the merge digests cover them so a conflict sees the change; export copies them. Twelve pipeline tests (including a declared-huge PNG refused before decoding) plus the new core tests pass with the rest of the workspace. The v3 spec and ADR-0057 (still proposed) now name the fields as built.

- 2027-01-01: Phase A2 done. `EntryView`/`FolderView` carry `website` (text) and `icon_image` (base64 PNG text); `NewEntryRequest` carries `website`; the changes requests carry `website`/`clear_website` and `icon_image_base64`/`clear_icon_image` (entries) and `icon_image_base64`/`clear_icon_image` (folders), decoded through the pipeline so only a prepared PNG can reach the vault; a bad base64 or non-image is an `invalid_input`. The generated TS types were regenerated and every screen-side fixture that builds a full view or request literal was updated; the form builders emit the new fields as placeholders until Phase B wires the editors. Typecheck, the app suite (524 tests) and `scripts/check.sh` pass.

## Next step
Phase B: the editors and screens — the upload control and website field in the entry editor, the upload control in the folder editor, and the icon display on the account card, search results and folder rows; then Phase C, the opt-in desktop favicon fetch.