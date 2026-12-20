# ADR-0045: Changing the device password removes the old-format copies

- Status: accepted
- Date: 2026-12-20
- Related tasks: TASK-0064 (finding F-03 of TASK-0013)
- Related ADRs: ADR-0027 (a new vault key on every password change), ADR-0030 (the old file is kept before the first save in a new format)

## Context
Before the first save of a vault that was read in an older format, the old file is kept beside it as `vault.mfa.v<n>.bak` (ADR-0030), so that a failed upgrade or a downgrade does not lose the vault. That copy is a complete vault with the password and vault key of its day. ADR-0027 makes a password change give the vault a new key, so that the old password no longer opens anything; the copy defeats that: it still opens with the old password and shows every seed as of the migration, and file-sync or backup tools may have copied it.

## Options considered
1. Keep the copies for ever (today). Rollback stays possible; a changed password protects nothing for anyone who migrated.
2. Remove the copies when the password has been changed (this ADR). A downgrade after a password change is no longer possible; the purpose of the change, because of a leaked or old password, is kept.
3. Re-encrypt the copies with the new password. Keeps rollback, but needs the old format's writer, which is not kept.

## Decision
Option 2. After a password change has been **written**, the storage removes every copy it made. If the write fails, nothing is removed and the old vault is intact. If the removal itself fails, the password change stands and the error is reported, so that the person knows a copy may remain.

## Consequences
- A vault whose password was changed cannot be taken back to an older app version; the copy was only ever meant as a safety net around the migration itself.
- `Storage` gains `discard_copies`; the file storage removes `<vault name>.*.bak` in the vault's folder and nothing else.
