# ADR-0052: The export file is a vault file made for the purpose

- Status: proposed
- Date: 2026-12-21
- Related tasks: TASK-0078
- Related ADRs: ADR-0011 (vault file format), ADR-0018 (sync keys), ADR-0027 (key handling), ADR-0004 (importers)

## Context
There is no way to move accounts between two copies of the app that keep separate vaults (a debug and a release build, an old and a new phone), and no backup other than sync. Letting one app ask another for its data was rejected: Android keeps app data private, an inter-app channel that hands out seeds would be a malware target, and builds signed with different keys cannot rely on signature checks. A file the person carries is the safe route.

## Options considered
1. A new container format with its own header and cryptography.
2. A readable file (JSON or text) with a warning. This exists as an explicit, confirmed option in the project rules, not as the default.
3. The vault format itself (ADR-0011): a vault file, sealed with a password chosen for the export, holding a copy of the chosen parts.

## Decision
Option 3. An export is a vault file created with a new random vault key and a password the person picks when exporting (checked for strength like the device password), at the device's tuned Argon2id cost. Nothing new is invented: the same header, the same authenticated encryption, the same cost ceilings, the same payload decoder with its size limits and migrations.

- **What goes in (first stage):** accounts, with everything they carry, and, if chosen, the folders and which account sits in which. Without folders every account is written outside any folder.
- **What never goes in:** the device password, the biometric wrapping, this device's sync targets and keys, placements and the history. Even a file that carries such fields is read without them. (Sync information as an option is a later stage and needs its own decision here.)
- **Marker:** the payload's unknown-fields map carries `export: "mfa-provider/1"`. Reading refuses a vault file without it, so a person cannot "import" a real vault by mistake and a real vault is never taken for an export.
- **Importing:** accounts go through the existing import preview, with its look-alike and duplicate checks. Folders are matched by name under the same parent and created when missing; the file's ids are not reused.
- **Names:** the person chooses where the file goes (`.mfaexport`); the app never picks a place and never keeps a copy.

## Consequences
- An export is as sensitive as the vault: anyone with the file and its password has every seed. The dialog says so, and says that a weak password makes a leaked file easy to open.
- A later app version can still read old exports through the payload migrations.
- Because the file is a vault file, anyone who knows the password could open it with the app's own code; the marker is a safety against mistakes, not a security boundary.
- Phone to phone and PC to PC sync carry-over (later stage) must not weaken the rule that sync keys are only ever stored inside an encrypted vault or sync file.
