# ADR-0055: Marking duplicates on their cards, and filtering by the same code

- Status: proposed
- Date: 2026-12-24
- Related tasks: TASK-0082, TASK-0051 (the look-alikes warning), TASK-0080 (the unified conflict view)
- Related ADRs: ADR-0034 (sync targets), ADR-0039 (merging folders)

## Context
The look-alikes warning lists every doubled account and folder in a summary box above the list. The cards themselves carry no mark, so a duplicate hides in plain sight among normal-looking accounts — and a sync file that still carries the doubled records of the old id bug can bring a code back into a vault that was just cleaned (testing found "Webserver" twice this way: the import marked its repeat to skip, the sync added the other copy back). The user asked for the marks on the cards, floated linking the cards to each other, then doubted links for groups of three or more and suggested filtering by the same key instead. The warning's "Some things are here twice" is also wrong when a group holds three or more.

## Decision
- Every account that shares its code with another carries an amber warning mark on its card — the same warning language as the notice, and never the secret.
- Clicking a mark shows every account that holds that code, whatever the group size, under a banner that says how many are shown, with "Show all accounts" to go back. The view is anchored on the clicked account and re-derived from the current doubles, so it empties itself when the doubles are cleaned up.
- No links between cards: considered, not taken — links are awkward for three or more, and the filter already shows the whole group at once.
- The look-alikes lookup moves into the entry list; the notice becomes presentational (it receives what was found), so the marks and the notice always describe the same doubles.
- Wording: "Some things appear more than once" replaces "Some things are here twice".
- Folder cards keep no mark for now: a doubled folder is offered a merge in the notice, and marks there can follow if they prove needed.

## Options not taken
- Linking each card to its twins: awkward for groups of three or more, and redundant with the filter that shows the whole group at once.
- Each card looking up its own duplicates: N lookups per list, and the marks and the notice could disagree.
- Sync refusing a record whose content matches an entry already held: a bigger change to id-based sync (ADR-0034); the doubled records already in an old sync file are cleaned with the marks and the notice instead.

## Consequences
+ A duplicate is visible where the person looks, and the whole group is one click away, however big.
+ One lookup feeds the marks and the notice; they cannot disagree.
+ The group view heals itself when the doubles are deleted: the anchor leaves the groups and the list returns to its usual shape.
- The entry list owns the lookup now; the notice is presentational and its tests hand it what it shows.
- The mark adds a button to every doubled card, and the group view hides the folders and the notice while it is open.