# TASK-0074: Wipe the base64 of import files and photos, and guard every secret parameter

- Status: done (shipped in the first release, not yet versioned; checked 2026-12-21)
- Created: 2026-12-21
- Updated: 2026-12-21
- Related ADRs: ADR-0050
- Review findings: F-28 (TASK-0013, third pass)

## Goal
The `String` parameters of commands that carry seeds (import file, QR image) are wrapped in `Zeroizing` at once, and the wiping test knows every secret-bearing parameter name, including `sync_password`.

## Acceptance criteria
- [x] `import_preview`, `draft_from_image` and `sync_secret_from_image` wrap their string in `Zeroizing`
- [x] The test lists `sync_password`, `file` and `image` (and any other secret-bearing name), and fails for an unwrapped one

## Decisions & notes (append-only, dated)
- 2026-12-21: Part of the release preparation (TASK-0066); the user asked for all findings of the third review pass to be addressed before the first release.

## Progress log (append-only, dated)
- 2026-12-21: Task created.
- 2026-12-21: The four commands wrap their string in `Zeroizing`; the guard test knows ten names, is a function, and has a test that proves it catches an unwrapped parameter.

## Next step
None: done.
