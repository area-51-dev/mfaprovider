# ADR-0043: Activity history kept inside the encrypted vault, per device

- Status: accepted
- Date: 2026-12-08
- Related tasks: TASK-0055

## Context
Sync rounds, edits and deletions leave no trace. After a round the person cannot tell what it pulled, pushed or removed (see TASK-0054: a OneDrive conflict copy went unnoticed). Names of accounts are private; codes and seeds must never be written outside the vault (CLAUDE.md).

## Options considered
1. History inside the vault payload, local to each device, a bounded list of events. Encrypted with the vault; gone with it.
2. History inside the sync file, shared by all devices. One timeline, but every event enlarges the file and travels through the cloud; devices would merge logs.
3. A plain log file next to the vault. Simple, but names of accounts would sit unencrypted.

## Decision
Option 1. Each event: time, kind, a short text made of names and counts only (never a secret, never a one-time code), and for sync rounds a per-target result (counts of accounts and folders added, updated and removed; wrote or not; failure code). Bounded to the newest 500 events; the oldest fall off. A "Clear history" button deletes it. Events made while the vault is locked (background fetch, ADR-0038) are written when the merge happens at unlock, so the history never needs keys while locked.

## Consequences
- The vault format gains a field (migration needed; older apps ignore it as an unknown extra).
- Each device shows its own actions, including what a sync did to this device.
- Deleted account names stay in the history until it is cleared or they fall off: a privacy trade-off, the reason for the clear button.
- Needs the merge to return a report of what it changed (core work first).
- Confirmed by the user on 2026-12-09: per device, 500 events, names of deleted accounts stay in the history.
