# Idea: append-only sync files (an event log instead of snapshots)

- Status: idea, not committed (no task, no ADR yet)
- Created: 2026-12-24
- Discussed: 2026-12-24 (session with the user, after the TASK-0078 testing pass)

## The idea

Today a sync file is a **snapshot**: a device seals its whole vault state into one file, and the next round replaces it. When two devices edited while offline, the merge (ADR-0008, merge rules in ADR-0018) keeps the newest version per record id — for the *same* record, the older edit is silently dropped (last writer wins by timestamp).

The proposal (the user's): make the sync file **append-only** — every change (addition, edit, deletion) is *appended* as an event instead of overwriting state. The app computes the current state by replaying the log ("calculates the latest step"), merges, **shows the outcome to the user**, and the user decides when to **purge** the file. Sync files would no longer immediately overwrite changes; they append to them.

## The terms

- **Append-only log** / **event log** — the file itself: writes only append, nothing is overwritten.
- **Event sourcing** — the pattern: store every change as an event, derive state by replaying them.
- **Compaction** (log compaction) — the purge: replacing a long log with a snapshot of the state it produced.
- **Snapshot vs delta/incremental sync** — the current file is a snapshot; the proposal is deltas.
- **CRDT** (conflict-free replicated data type) — a *different* family: state types that merge mathematically without coordination. Not what this proposal describes (append + the app merges + the user purges is event sourcing), but the known alternative for same-record conflicts.
- Closest real-world analogs: **Git** (its object store is append-only — commits are never rewritten — and `git gc`/repack is exactly compaction) and **LSM trees** in databases (append immutable segments, merge in the background).

## What it would take in this app

1. **The format cannot simply grow.** The sync file (format v3, ADR-0034) is one sealed blob — encrypted and authenticated as a whole, opened with the target's master key (ADR-0018). ADR-0040 goes further: the file *ends where its header says* and later bytes are ignored. Appending bytes to today's file would not even be read. The format would need **segments**: many individually sealed records plus an index (or a per-record MAC chain). Old app versions cannot read the new format; ADR-0019's "tolerance of old reads" would need a migration story.
2. **Concurrent appends still collide.** Two devices appending to the same cloud file: the cloud sync (Dropbox, Nextcloud, …) does not merge two appends — one wins, or a "conflicted copy" appears. Devices would need **namespaces** — each appends only to its own section (or its own file) — or a revision check before appending. The merge problem does not vanish; it moves from "who overwrites whose state" to "who may append where".
3. **Replay grows between purges.** Computing state means replaying the whole log; until compaction the file grows and every sync round moves more bytes.
4. **Compaction must be safe for offline devices.** A compacted snapshot has to record what it covers ("everything up to position X"), and a device that was offline for a month must know whether its events survived or were compacted away — or it silently loses changes. Devices track positions; the purger would want to know that every device caught up, or explicitly accept dropping the history of a lagging one.
5. **The user's twist maps onto work already done.** "Don't overwrite, append, let the app merge and show the outcome, then the user purges" is exactly the direction of the unified conflict view (TASK-0080): the app computes and shows the outcome, the user decides. With an event log the log *is* the history — a conflict view could show what each device appended, and "purge" becomes a confirmed user action.

## Honest assessment

The doubling that prompted this idea was an **id** problem, not a snapshot problem: the import gave records fresh ids and the merge matches by id only. Id reuse (ADR-0052, revised 2026-12-24) fixes that, and the existing merge already keeps both sides' changes when devices edit *different* records. What append-only genuinely buys:

- **Same-record conflicts become visible and user-resolvable** instead of silent last-writer-wins: both versions sit in the log as events, and a conflict view can present them side by side.
- **An audit trail**: every addition, edit and deletion is on record; deletions stop being bare tombstones.
- **Safer long-offline merges**: a device returning after a month can see exactly what happened while it was away.

What it does not buy: magic convergence. Two devices editing the *same* record still need a per-record resolution rule — newest wins, the user chooses, or a CRDT-style merge type.

This is a major format change, not a tweak: a new file layout, a sealing scheme, per-device namespaces, replay, a purge flow, and a migration. It is parked here rather than tasked; if the conflict history proves its worth in testing, it becomes a task with its own ADR.

## Open questions before this becomes a task

- Segmentation format: individually sealed events with an index, or chunks with a MAC chain? (Drives file size, replay speed, and what "purge" means.)
- Per-device namespaces: one file per device, or sections inside one file? (Cloud providers handle whole-file replacement far better than partial appends.)
- How purge/compaction is triggered and confirmed, and what a lagging device sees afterwards.
- The migration path from snapshot files, and the compatibility window with old app versions (ADR-0019).
- Whether a CRDT-style merge rule for same-record edits is worth the complexity versus "show both, let the user choose".