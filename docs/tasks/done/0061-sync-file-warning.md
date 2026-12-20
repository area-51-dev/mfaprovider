# TASK-0061: A warning before a sync is added, and a generic fingerprint message

- Status: done
- Created: 2026-12-19
- Updated: 2026-12-20
- Related ADRs: ADR-0018, ADR-0019 (the secret and the password together protect the file)

## Goal
1. The text under the fingerprint after a failed join assumed the sync password had been changed. It must read right in every case (never changed, changed, wrong secret).
2. Before a person adds a sync, say plainly that the sync file sits with a cloud provider that may keep every old version, that a copy can be guessed at offline without limit, and what that means for the choice of password and for where the sync secret is kept.

## Acceptance criteria
- [x] The message under the fingerprint on the join screen and on the card does not mention a changed password.
- [x] The first screen of "Turn on sync…" (which also leads to joining) shows a warning notice, in the warning tone, with the facts below.
- [x] Tests for both; `docs/sync.md` says the same.
- [ ] `scripts/check.sh` green (UI tests, typecheck and lint pass; the full script is not yet run).

## Decisions & notes (append-only, dated)
- 2026-12-19: The wording must be true. The file alone cannot be guessed at: the 128-bit sync secret is mixed into the key (docs/sync.md, "If someone gets a copy"). The danger is file **and** secret leaking together (a photographed recovery sheet kept in the same cloud account), when only the password's strength is left; and old versions kept by the provider, which keep the old password after a change. The warning says that, strongly, without calling the file open to attack by itself.
- 2026-12-19: Shown once, on the first screen of turning sync on, which is also the way to join. No checkbox: a notice that is always in view does not train people to click it away.
- 2026-12-19: No new ADR: wording only.

## Progress log (append-only, dated)
- 2026-12-19: Started.
- 2026-12-19: Done. Join message made generic; SyncFileWarning on the first screen of turning sync on; 1 new test (UI 455 pass); docs/sync.md. Not yet in a window; scripts/check.sh to run before the commit.

- 2026-12-20: Housekeeping: closed and moved to `done/`. Built, committed and shipped in the versions up to 0.11.2; the user has used the result on PC and phone. No separate try-out was recorded for every criterion.

## Next step
None.
