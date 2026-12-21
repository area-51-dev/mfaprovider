# TASK-0076: Project site and user documentation at mfaprovider.area-51.dev

- Status: in-progress
- Created: 2026-12-21
- Updated: 2026-12-21
- Related ADRs: ADR-0051

## Goal
A public website for people who use the app (download, install, first steps, accounts, sync, security, privacy policy, help) and for people who build on it (where the code, architecture and decisions are), published with GitHub Pages at `https://mfaprovider.area-51.dev`.

## Acceptance criteria
- [x] `site/` holds the pages, a plain layout and style sheet (no theme, no JavaScript, no third-party requests), a `CNAME` file and no private notes (ADRs, tasks and session notes stay out of it)
- [x] `.github/workflows/pages.yml` builds `site/` with GitHub's own actions (all pinned) and deploys it on every change under `site/`
- [ ] The first build is green and the pages open at the github.io address
- [ ] The user adds the DNS record; Pages shows the domain as verified and HTTPS is enforced
- [ ] `https://mfaprovider.area-51.dev/privacy/` is the privacy policy address entered in Google Play
- [ ] After the 0.12.0 release the download page names real file names and the README no longer says "not yet released"

## Decisions & notes (append-only, dated)
- 2026-12-21 (user): the site is wanted, at `mfaprovider.area-51.dev`.
- 2026-12-21: Google Play needs a privacy policy address, so that page is written first-class (what the app does and does not do with data).
- 2026-12-21: DNS is the user's: a `CNAME` record `mfaprovider` pointing to `area-51-dev.github.io` at whoever hosts `area-51.dev`. A TXT record for GitHub's Pages domain verification is recommended so no one else can claim the name.

## Progress log (append-only, dated)
- 2026-12-21: Task created.
- 2026-12-21: Written: ADR-0051, `site/` (home, download, getting started, accounts, sync, security, privacy, help, developers), the Pages workflow. Not yet built on GitHub.

## Next step
Push, enable Pages with the Actions source (`gh api -X POST repos/area-51-dev/mfaprovider/pages -f build_type=workflow`), watch the first build, then the user adds the DNS record and Claude sets the custom domain and HTTPS.

## Progress (2026-12-21)
All pages written (download, getting started, accounts, sync, security, privacy, help, developers). Next: push, enable Pages (Actions source), DNS CNAME, custom domain + HTTPS.
