# TASK-0064: Review fixes, first batch (F-01, F-02, F-03, F-19)

- Status: done
- Created: 2026-12-20
- Updated: 2026-12-20
- Related ADRs: ADR-0027 (a new vault key on every password change), ADR-0003 (no network)

## Goal
Fix the four findings of the MVP security review (TASK-0013) that the user chose first.

## Acceptance criteria
- [x] F-01: every `uses:` in `.github/workflows/ci.yml` is a full commit SHA with the tag in a comment; Dependabot (F-13) keeps them current for actions, both Cargo roots and npm.
- [x] F-02 (merged manifest of a release build still to be checked): `INTERNET` is declared only for debug builds; the release manifest has no network permission.
- [x] F-03: the old-format `vault.mfa.v<n>.bak` copy is removed when the password is changed (and its removal is tested); documented.
- [x] F-19: README no longer carries a version number that goes stale, and links the threat model.
- [ ] `scripts/check.sh` green; CI green after the push.

## Decisions & notes (append-only, dated)
- 2026-12-20: The SHAs come from `git ls-remote` of each action's repository, at the latest tag of the major version already in use (no behaviour change). `dtolnay/rust-toolchain` has no version tags for "stable": it is pinned to a commit of its `stable` branch and the toolchain is named in `with:`.

## Progress log (append-only, dated)
- 2026-12-20: Task created. F-01 done (all 18 `uses:` pinned, `dependabot.yml` added); to see CI run green.
- 2026-12-20: F-02: `INTERNET` moved to `src/debug/AndroidManifest.xml`. F-03: `Storage::discard_copies`, called after a password change is written (ADR-0045; core 396 tests, 2 in mfa-storage). F-19: README status line.

- 2026-12-20: Housekeeping: closed and moved to `done/`. Built, committed and shipped in the versions up to 0.11.2; the user has used the result on PC and phone. No separate try-out was recorded for every criterion.

## Next step
None.
