# ADR-0059: What happens to a record that changes sync target

- Status: accepted (user, 2027-01-02: "please let's resolve all the issues before publishing")
- Date: 2027-01-02
- Related tasks: TASK-0092

## Context
ADR-0034 says a folder moved to another target is recreated under new ids and deleted in the old
file. It does not say what happens when a single account changes target by being moved between
folders, or when a placed folder is deleted. The code does nothing special in either case.

## Options considered
1. Treat an account move like a folder move: delete in the old file, new id in the new one.
2. Refuse moves across targets. Simple, but moving accounts between folders is everyday use.
3. Let accounts keep their own target whatever folder they are in. Contradicts ADR-0034.

For a deleted folder: a) contents keep the folder's target; b) contents follow where they land.

## Decision
Options 1 and a. Deleting a folder is tidying, and must not publish or unpublish anything.
Moving an account is an explicit choice of folder, so it takes that folder's target. This includes
moving it out of a device-only folder to the top level, where it follows the default sync; the UI
says so.

Also decided, after the user asked for a confirmation on moves between syncs:
- A move that changes where something syncs (including into or out of "this device only") asks for
  confirmation first, naming what leaves which sync and where it goes.
- Only top-level records carry a placement of their own. Anything inside a folder follows the
  folder, so an account and its folder cannot disagree.

## Consequences
+ What the app shows as the place of an account is where it is.
- A moved account gets a new id, so other devices see a deletion and a new account.
- After deleting a device-only folder, its accounts stay device-only outside any folder.
