# ADR-0053: Multiple vaults in one app, each with its own password

- Status: proposed
- Date: 2026-12-23
- Related tasks: none yet — a task opens when this is built
- Related ADRs: ADR-0047 (one identifier, one data folder), ADR-0052 (the export file — the way between vaults), ADR-0003 (the vault encryption model)

## Context
The app keeps exactly one vault per machine, at a fixed path under the app data folder named after the single identifier (ADR-0047). A person who wants a second vault — personal accounts beside work accounts, or a vault for testing — has nowhere to put it: a second install shares the same folder, and two processes on one vault file silently overwrite each other's saves (there is no single-instance guard today). Export/import (ADR-0052) can move a vault's contents, but there is no second vault to move into, and testing the round trip needs a second install or a folder shuffle. The user asked for multiple vaults on the PC and described the shape below.

## Options considered
1. **Side-by-side installs** — one build channel gets its own identifier and data folder, the way ADR-0046 did and Android debug builds still do. Rejected as the answer: two apps to install and update, installer-name clashes, and it gives two apps rather than two vaults for one person.
2. **True multi-instance of the same install** — two windows, each with its own data. Rejected: the data folder is per app id, not per process, so it needs a vault-path argument plus a lock keeping processes off the same file, and a second running copy of a security app is more surface for the same result option 3 gives.
3. **Multiple vaults inside one app** — several vault files side by side, one open at a time, the app lists them.

## Decision
The proposed shape, as the user described it:
- The app keeps several vault files side by side in its data folder; each vault has a name chosen when it is created. The vault that exists today at the old path becomes the first vault — nothing is orphaned, unlike the identifier move of ADR-0047.
- Opening the app lists the vaults; a person changes vault through the app, never by launching a second copy.
- The vaults are not listed before the person passes the app's **general password**; the general password gates the list. (This is the reading of "they should not be listed" taken here; see the open questions.)
- Opening a vault needs **that vault's own password**. Passwords are per vault; no password is shared between vaults.
- One vault is open at a time. Everything a vault carries stays in its file — accounts, folders, sync targets and sync state, history — so per-vault sync comes for free.
- The general password gates the list; it is not a key and encrypts nothing. Disk access still needs each vault's own password.
- This does not remove the need for a single-instance guard (a separate concern): one process per vault file stays the rule, and two processes on one file remain a silent-clobber hazard.

## Open questions (settle before acceptance)
- What exactly the general password gates. The user described "a general password, and a per-vault password"; the reading taken here is that it gates the vault list, so vault names are not visible before it. The alternative — the list is visible and only the vaults need passwords — is simpler but shows vault names to anyone who opens the app.
- What a forgotten general password does: the vaults themselves still open with their own passwords, but the list is the way in. Is there a recovery, or is a forgotten general password a lockout?
- Which settings are per vault (auto-sync, biometrics, idle-lock) and which are per app.
- Whether biometric unlock wraps each vault's key separately or is available for one vault only.
- Whether the number of vaults is bounded.

## Consequences
- A person keeps separate vaults on one machine, each encrypted under its own password; export/import becomes the way between them, and "export here, import there" becomes testable inside the app.
- The unlock flow gains a step (general password → list → vault password). Shoulder-surfing protection improves — vault names stay hidden until the general password — but a forgotten general password may lock the list out.
- The data folder holds several encrypted vault files; "delete the folder to start over" (README) now deletes all of them, and the docs must say so.
- Follow-ups: the single-instance guard (separate task), docs for creating and switching vaults, and a migration note that the old single vault becomes the first vault.