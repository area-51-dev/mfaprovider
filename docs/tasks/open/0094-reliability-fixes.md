# TASK-0094: Password change result, phone sync write check, temporary file name

- Status: in-progress
- Created: 2027-01-02
- Updated: 2027-01-02
- Related ADRs: ADR-0040, ADR-0045
- Findings: TASK-0091

## Goal
Operations that worked are reported as worked, and two writers cannot share a temporary file (F6, F10, F8).

## Acceptance criteria
- [x] A password change that was written is reported as done, drops the biometric wrap, and warns if old copies remain
- [x] A phone write that leaves an old tail counts as written (ADR-0040)
- [x] Each write uses its own temporary file
- [x] Tests for each

## Decisions & notes (append-only, dated)
- 2027-01-02: Planned from the TASK-0091 review. Own minor version when finished.

## Plan
1. `session.rs` `change_password`: a `discard_copies` failure becomes a warning in the result, not
   an error; `PasswordChangeView` carries it.
2. `ipc/sync_file.rs` `write_and_check`: accept a read-back that starts with the written bytes
   (return the version of what was read).
3. `mfa-storage` `temp_path`: add a random suffix; remove leftovers on the next write.
4. Hardening, not reachable from the app today: `apply_import` and `import_export` check website
   and icon sizes before applying anything (as their comments promise), and `decode_shared` refuses
   a `history` field as it refuses `syncs`.

## Progress log (append-only, dated)
- 2027-01-02: Task created with the plan; no code changed.
- 2027-01-02: Done in 0.17.0, not committed. Stale temporary files (older than a minute) are removed after a
  write. Hardening item 4 of the plan is not done.
- 2027-01-02: Item 4 done: both imports check website and image sizes before applying, and a
  shared file with a history is refused. In 0.18.0.

## Next step
Move to done after the user has used 0.18.0.
