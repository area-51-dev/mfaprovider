# TASK-0073: Refuse invisible and direction-changing characters in a sync name

- Status: done (shipped in the first release, not yet versioned; checked 2026-12-21)
- Created: 2026-12-21
- Updated: 2026-12-21
- Related ADRs: ADR-0050
- Review findings: F-27 (TASK-0013, third pass)

## Goal
`is_valid_name` refuses format characters (zero-width, bidirectional overrides, tags) as well as control characters, in the core, and the join screen says the name comes from the file and is not yet verified.

## Acceptance criteria
- [x] Names with U+200B-200F, U+202A-202E, U+2060-206F, U+FEFF, U+00AD, U+061C, U+180E or tag characters are refused when made and when read
- [x] The join screen labels the name as read from the file, before any key checked it
- [x] Tests in the core and in the UI

## Decisions & notes (append-only, dated)
- 2026-12-21: Part of the release preparation (TASK-0066); the user asked for all findings of the third review pass to be addressed before the first release.

## Progress log (append-only, dated)
- 2026-12-21: Task created.
- 2026-12-21: `is_valid_name` refuses Cf format and bidi characters (emoji variation selectors stay), tested in the core; the join screen says "Name written in the file, not checked yet", tested.

## Next step
None: done.
