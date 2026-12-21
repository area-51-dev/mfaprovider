# TASK-0079: "Send feedback / report a problem" button

- Status: open
- Created: 2026-12-21
- Updated: 2026-12-21
- Related ADRs: ADR-0033 (opening the project link); a new ADR for the second link

## Goal
A button in the app (menu or About) opens the browser on the project's "new issue" page with a pre-filled template: app version, platform, and prompts for what happened and what was expected. The person reads it and submits it as themselves.

## Decisions & notes (append-only, dated)
- 2026-12-21: The app does not create issues itself. That would need a GitHub token inside the app (public to anyone who unpacks it) or a server (there is none), and the Android app has no internet permission by design. A pre-filled link needs neither.
- Nothing from the vault goes into the link: no account names, no codes, no history, no logs.
- The link is built in Rust from fixed parts (as in `open_project_page`); the page cannot choose the address. Keep the query short (browsers and GitHub limit URL length).
- Needs a GitHub account; consider an "email" alternative only if the user gives an address to publish.

## Acceptance criteria
- [ ] Issue form template in `.github/ISSUE_TEMPLATE/` (bug report, feedback); a note that seeds, codes and sync secrets must never be pasted.
- [ ] A command opens the fixed new-issue address with the version and platform only; a test checks the exact URL and that nothing else goes in.
- [ ] Button in the UI with a line saying what will be sent (version and platform) before it opens.
- [ ] ADR; user docs (Help page) updated.

## Next step
After the first release: write the ADR and the issue template.
