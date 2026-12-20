# TASK-0058: The unlock screen never hangs on the fingerprint

- Status: done
- Created: 2026-12-15
- Updated: 2026-12-20
- Related ADRs: ADR-0016 (biometric key), ADR-0032 (the service is not held during slow I/O)

## Goal
Coming back to the app on the phone never leaves "Unlocking…" stuck. A fingerprint prompt that never shows or never answers ends by itself, and the password always works meanwhile.

## Acceptance criteria
- [x] Shell: the service lock is not held while the fingerprint is asked for (only to check beforehand and to unlock afterwards); test that proves it.
- [x] Android plugin (compiles, not yet tried on the phone): the prompt starts only when the activity is resumed; a failure to start is reported; a time limit (30 s) ends a prompt that does not answer; the call is answered exactly once.
- [x] UI: the password box and Unlock button stay usable while the fingerprint is pending; a call that does not answer within 45 s is dropped with a short message; tests.
- [ ] clippy, fmt, typecheck, lint, build, `scripts/check.sh` green.
- [x] Version 0.7.0.
- [ ] Seen on the phone: coming back after a lock or a long time away unlocks or falls back to the password.

## Decisions & notes (append-only, dated)
- 2026-12-15: User reported that after returning to the app on the phone the button says "Unlocking…" and nothing happens. Phone log: no prompt from this app, no app errors. Cause (likely, not seen): the app asks for the fingerprint by itself on return; the Rust command holds the one service lock while it waits for Android's answer; Android's BiometricPrompt silently refuses to start when the activity is not ready, and never calls back; so the lock is held forever and every command, including the password path, waits. Also the password input was disabled while the fingerprint was pending.
- 2026-12-15: The Google Play services Keystore errors seen in the same log (uid 10167) are not this app's.

## Progress log (append-only, dated)
- 2026-12-15: Started.

- 2026-12-15: Built. Shell: `SharedBiometrics` (provider behind its own lock), `unlock_with_biometric(access)` in three steps (check under the service lock, ask without it, unlock under it), two tests (not held during the prompt; held only for the checks); existing biometric tests go through the same function; shell 269 tests. Android `KeystorePlugin.kt`: `Answer` (answers once), prompt started only when the activity is RESUMED (otherwise on resume), start failures reported, 30 s limit cancels the prompt and reports `cancelled`. UI `UnlockScreen`: the fingerprint has its own pending state (`asking`), the password box and button stay usable, a call silent for 45 s is dropped with a message; 2 tests; version 0.7.0.

- 2026-12-20: Housekeeping: closed and moved to `done/`. Built, committed and shipped in the versions up to 0.11.2; the user has used the result on PC and phone. No separate try-out was recorded for every criterion.

## Next step
None.
