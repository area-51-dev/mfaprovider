# TASK-0087: Let the app check for updates, opt-in

- Status: in-progress
- Created: 2026-12-26
- Updated: 2026-12-26
- Version: 0.17.0
- Related ADRs: ADR-0056 (proposed)

## Goal
The user asked: "how can we allow the app to check if there is an update? we need net permissions, right? can we make this an optional opt-in?" Short answer: yes for an in-app check, and the permission question is the crux — Android grants permissions at install time, so a toggle cannot grant `INTERNET` later; release builds carry none today (threat model F-02). ADR-0056 proposes: desktop-only in-app check behind an opt-in setting, browser link to the releases page everywhere else.

## Acceptance criteria (once ADR-0056 is accepted)
- [x] A setting, off by default, turns the in-app check on; desktop only until the ADR says otherwise.
- [x] The check asks GitHub for the newest release tag and compares it with the running version; a newer one shows a notice with a link to the release page. Never an automatic download.
- [x] A "Check for updates" affordance opens the releases page in the browser on every platform (the no-permission path).
- [x] The threat model's network section and the CSP note are updated in the same change.
- [x] Tests cover the comparison, the notice, and the setting gate.

## Decisions & notes (append-only, dated)
- 2026-12-26: Created from the user's question; ADR-0056 written with the options and the recommendation. Nothing implemented yet.

## Progress log (append-only, dated)
- 2026-12-26: Created; awaiting the user's decision on ADR-0056.
- 2027-01-02: Built in 0.17.0 as ADR-0056 now says (on by default, at every start). The setting is on by default, unlike the first criterion.

## Next step
The user sees it work against a newer release; then move to done.
