# ADR-0063: Deleting the vault removes this device's data only

- Status: accepted (user request, 2027-01-02)
- Date: 2027-01-02
- Related tasks: TASK-0099

## Decision
"Delete vault" removes the vault file, its old copies and the biometric unlock, after the device password is typed. It writes nothing to any sync file, so no deletion reaches other devices.

## Consequences
- Accounts that are in no sync file are gone for good; the screen says how many there are.
- Sync secrets are stored in the vault. Joining a sync file again needs its secret and sync password, so the screen says to note them first.
- A forgotten password cannot be got round this way.
