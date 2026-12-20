# ADR-0048: The sync's name lives in the sync file

- Status: accepted (user, 2026-12-20)
- Date: 2026-12-20
- Related tasks: TASK-0069
- Refines: ADR-0021 (names in password managers), ADR-0018 (sync keys); amends the [sync file format](../specs/sync-format-v1.md) with version 2

## Context
The two sync names in password managers were fixed, so a second sync overwrote the first one's entries. A device that joins has to know the name before it can decrypt anything, and every device of one sync should show the same name.

## Options considered
1. A name in the readable header. One source for every device; a file-format change; the name is visible to whoever holds the file.
2. A short code derived from the sync id. No format change; not readable by a human.
3. Both.

## Decision
Option 1 (the user's choice).
- **Format version 2**: after the 125-byte password slot comes one length byte and the name in UTF-8 (1 to 64 characters, at most 255 bytes), then the body nonce as before. The whole header including the name is authenticated by the body, so only a holder of the master key can change it. Version 1 files (no name) are still read.
- The password slot is not touched by a rename. Its authentication data and the lock id use the slot with the version field read as 1, so a version 1 slot becomes a version 2 slot without the sync password, and renaming does not look like a password change.
- **Naming**: asked when sync is turned on. Names on one device are unique, compared without regard to case and surrounding spaces. A join whose file name is taken here is refused until the user renames the local sync.
- **Renaming** writes the file: it is a change every device sees, so it is not a local label. The local name changes only once the file has been written. It needs no password.
- **Other devices** adopt the new name on their next sync and say so: "renamed from X to Y". If the new name is taken on that device, they keep their own and say so until one of the two is renamed.
- **Version 1 files** get the writing device's name the next time any device writes them.
- Password manager names: `mfa-provider sync password (<name>)` and `mfa-provider sync secret (<name>)`; a version 1 file keeps the old fixed names until it has a name.

## Consequences
- Whoever holds the file can read its name. The name must not be secret; the screen where it is chosen says so.
- A version 1 app refuses a version 2 file ("needs a newer version"). Nothing is published yet.
- Concurrent renames: the last writer wins.
