# TASK-0085: A "What's new" dialog for every update

- Status: in-progress
- Created: 2026-12-25
- Updated: 2026-12-25
- Related ADRs: none; the first official beta (v0.14.0) should ship with it

## Goal
The user realised, at the first official beta, that an update gives no indication of what changed: "we need a 'what's new' dialog for each update! let's do that and then i think we are ready for our first version (let's still have it at 0.X but make it our first official beta release." When the app starts on a version the person has not seen the notes for, a dialog shows that version's short, curated notes once; later versions show their own.

## Acceptance criteria
- [x] The notes live in the app (no network: the Android release has no network permission), one short entry per version.
- [x] The dialog shows once per version, after the version changes, and never blocks the vault from being opened (dismissable, and skipping is possible).
- [x] The seen version is remembered across restarts. A device that has never seen notes shows the current version's notes once — this also covers updating from a build older than the dialog, which is indistinguishable from a fresh install (see the note below).
- [x] Tests cover showing, not showing again, and the fresh-install case; typecheck, lint and the suites pass.
- [ ] The About page lists the notes per version (newest first), so the texts can be referred to after the dialog is gone.
- [ ] The v0.14.0 beta ships with the dialog and its first entry.

## Decisions & notes (append-only, dated)
- 2026-12-25: Created from the user's request before the first official beta. No ADR: the decision (bundled curated notes, no network) follows the existing threat-model posture (no network permission in the Android release) rather than changing it. The notes are hand-written per version, not parsed from CHANGELOG.md (which is long-form and not user-facing prose).
- 2026-12-25: The "fresh install shows nothing" criterion was wrong and is replaced: a device with no stored version cannot be told apart from one updating from a build older than the dialog (the user's phone is exactly that), and hiding the notes there would hide them from the very first beta update. So "never seen notes" shows the current version's notes once, and a fresh install sees them too — harmless, and arguably good onboarding.

## Progress log (append-only, dated)
- 2026-12-25: Implemented. `features/whats-new/`: a `WHATS_NEW` map (version → short bullets, first entry 0.14.0), the seen version in localStorage (`mfa-whats-new-seen`), and a `WhatsNew` dialog (base-ui dialog, "Got it" closes and remembers). Rendered from `App` above the session gate, so it appears at start on any screen and never blocks the vault. Tests: three logic tests and three component tests (shows and remembers, stays away when seen, stays away without notes and shows for a newer version). 6 tests pass.

- 2026-12-25: The user asked for the texts to be stored in the repo per version so the About section can refer to them. They already are — the `WHATS_NEW` map in `features/whats-new/whats-new.ts` is the single per-version source in the repo — so the remaining work was the reference: `whatsNewVersions()` lists the versions newest first (numeric per segment, so 0.14.0 beats 0.9.0), and `AboutScreen` gained a "What's new" section listing every version's notes as collapsible entries, newest open. Tests: ordering (numeric comparison) and the About section.

## Next step
Commit and push with the rest of the beta work; once CI is green on that commit, move the v0.14.0 tag onto it, let the release workflow build, and publish the draft release as the first official beta (pre-release). Add a WHATS_NEW entry with every later release.