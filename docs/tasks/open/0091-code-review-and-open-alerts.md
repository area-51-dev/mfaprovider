# TASK-0091: Full code review and the open Dependabot alerts

- Status: in-progress
- Created: 2027-01-02
- Updated: 2027-01-02
- Related ADRs: ADR-0003, ADR-0011, ADR-0018

## Goal
Review the code base (written with another agent/model) for security and correctness bugs, and
deal with the open Dependabot alerts by resolving them rather than dismissing them. Done when the
findings are reported with evidence and each alert is fixed or has a decision from the user.

## Acceptance criteria
- [x] Core (`core/`), shell (`app/src-tauri/`, Kotlin plugins), UI (`app/src/`), CI/release reviewed
- [x] Findings recorded here, ranked, each checked against the code
- [x] Each open alert (#1, #2 minimatch; #3 glib) resolved or put to the user

## Decisions & notes (append-only, dated)
- 2027-01-02: Review only; code changes for findings wait for the user's go-ahead.

## Progress log (append-only, dated)
- 2027-01-02: 3 alerts open on GitHub, no open Dependabot PRs. Baseline `scripts/check.sh` started.
  minimatch 10.2.6 comes only from `shadcn > ts-morph 26 > @ts-morph/common 0.27` (dev-only, but
  `src/index.css` imports `shadcn/tailwind.css`). glib 0.18.5 comes from Tauri's Linux GTK chain.

## Findings (append as confirmed)
- F1 high (reproduced, temporary tests): `put_entry_in_folder` and `delete_folder` ignore sync
  targets (`place_folder` and folder merge handle them). Synced -> device-only folder: stays in
  the cloud file, later drops out with no tombstone. Synced -> other target: in both files.
  Deleting a device-only folder uploads its accounts.
- F2 high (reproduced): an entry with its own placement (e.g. after changing the default sync)
  keeps it when moved into a folder (`targets.rs` `of_entry`), so it stays synced from a
  device-only folder.
- F3 medium (code reading, not tried in the app): `clipboard.ts` clears from a WebView timer;
  Chromium refuses clipboard writes from an unfocused page, the error is swallowed, so a pasted-
  elsewhere code likely stays. TASK-0072 (native clipboard) would fix it.
- F4 medium-low: `ipc/favicon.rs` `get_pinned` lacks `.no_proxy()`; reqwest uses system/env
  proxies by default, which bypasses the DNS pinning the threat model claims.
- F5 medium-low: nothing ever sends `SystemEvent::Suspended`; `on_suspend` is dead. Desktop
  sleep or screen lock does not lock (only the idle timer).
- F6 low-medium: `session.rs` `change_password` returns an error if `discard_copies` fails after
  the new vault was written: user is told it failed, biometric wrap is not dropped.
- F7 low: import "Replace" keeps only type/names/secret/params; notes, tags, icon, website of an
  export file are silently dropped (`entries.rs` `replace_entry`).
- F8 low: `mfa-storage` uses one fixed `<file>.tmp`; two devices writing a sync file on a shared
  folder can collide.
- F9 medium (code reading): `ShowSyncSecret.tsx` restarts its 60 s timer whenever `onClose`
  changes, which is every 5 s refresh of the Sync screen, so the secret never hides itself.
- F10 medium-low (code reading): `ipc/sync_file.rs` `write_and_check` demands an exact read-back,
  so the OneDrive tail that ADR-0040 tolerates is reported as a failed write.
- F11 low: `EntryList.tsx` shows failure messages in the success tone.
- F12 low: the duplicate lookup restarts with every one-second refresh.

- F13 low-medium (code reading): folder merge drops "identical" accounts without comparing
  website or icon image (`folder_merge.rs` `looks_the_same`).

## Local model run (qwen4-35b, all 13 batches)
Its leads led to F9-F13 and the hardening items in TASK-0094. Checked and rejected: Google import
hash numbers off by one, entry id text not parsing back, palette PNGs rejected, sync password not
normalised, `leave_target` moving nested records, new folders missing the default target, Kotlin
`null` name failing to parse, empty import password, idle lock not applied at start, endless
picker excuse, races under the service mutex. Lower-value leads were not all followed up.

## Plan
TASK-0092 (F1, F2), 0093 (F4, F5, F9), 0094 (F6, F8, F10), 0095 (F7, F11, F12, F13), 0072 (F3),
0096 (alerts). Order: 0092, 0093, 0072, 0096, 0094, 0095.

## Open points (2027-01-02)
1. Commit to a branch, pull request, CI; fix what Linux shows (needs the user's yes).
2. TASK-0092: cleanup steps for the user's sync files, tried on test vaults.
3. TASK-0097: Linux warning, then in-place update.
4. TASK-0093: lock on sleep (Windows, then Linux); test for the proxy guard.
5. TASK-0072: clear copied codes from native code; reproduce first.
6. TASK-0094 item 4 (input checks); TASK-0095: compare with the TASK-0084 freeze.
7. Hands-on test on Windows and the phone.
8. Warnings left: 17 duplicate versions (upstream), Android build deprecations (Tauri, Gradle);
   recheck with each Tauri release. Move to Tauri 3 stable when it appears.

## Next step
Order approved (user, 2027-01-02). Point 1: commit, push, pull request, CI. TASK-0098 (iOS) is
outside this order until the user decides.
