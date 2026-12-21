# ADR-0051: The project site is plain Jekyll pages, built and deployed by GitHub Actions to GitHub Pages

- Status: accepted
- Date: 2026-12-21
- Related tasks: TASK-0076

## Context
The project needs a public home with user documentation and a privacy policy (Google Play asks for its address), at `mfaprovider.area-51.dev`. The repository's `docs/` folder is the developers' working record (ADRs, tasks, session notes) and must not become the public site. A security-minded project should not load third-party code or fonts in a page about trust.

## Options considered
1. **Pages from the `docs/` folder of `main`.** No workflow, but it would publish ADRs, tasks and notes, and mixes two audiences.
2. **A site generator with its own dependencies** (a static site generator from npm, a theme). Nicer output, but another dependency tree to audit and keep current.
3. **Plain Jekyll (what GitHub's own `actions/jekyll-build-pages` builds) from a separate `site/` folder, with our own small layout and style sheet, deployed by a workflow.** Only GitHub-owned actions, no dependency to audit, Markdown pages.

## Decision
Option 3. The pages are Markdown in `site/`; one layout, one style sheet (light and dark by the reader's setting), no JavaScript, no external fonts, scripts, images or trackers. `.github/workflows/pages.yml` builds and deploys on every change under `site/`, using `actions/configure-pages`, `actions/jekyll-build-pages`, `actions/upload-pages-artifact` and `actions/deploy-pages`, each pinned to a commit. The custom domain is the `site/CNAME` file plus a DNS `CNAME` record that the owner adds. Deeper developer material (threat model, ADRs, sync format) is linked on GitHub, not copied.

## Consequences
+ No new dependency; the site can be read offline-fast and without third parties, which is also the privacy claim it makes.
+ The user guide has one place to be kept in step with the app; the release checklist should mention it.
- Plain styling and no search. A generator can replace this later without changing the pages.
- `docs/sync.md` and the site's sync page overlap; the site page is the short user version and links to the long one.
- The domain's DNS is outside the repository: if the record is removed, the site is unreachable at that name (the github.io address keeps working).
