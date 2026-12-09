# ADR-0041: Say which app keeps the sync file, and open it on request

- Status: accepted
- Date: 2026-12-06
- Related tasks: TASK-0050

## Context
On the phone the sync file is a document of a cloud app (ADR-0029). A write succeeds as soon as that app's local provider has the bytes. OneDrive uploads later; observed: when its own app is opened on that folder. A bare "Synced" therefore overstates what happened. No documented call lets another app force an upload; a direct cloud connection needs an app registration, which is a separate, undecided matter (ADR-0035).

## Options considered
1. Leave the wording, tell the user in documentation.
2. Name the keeping app, say a sync only hands the file over, and offer a button that opens that app.
3. Talk to the cloud directly (registration, sign-in, tokens).

## Decision
Option 2. The Kotlin plugin finds the provider of the document's address (`resolveContentProvider`), skips the system's own storage, and names the app by its label. The manifest declares a `<queries>` entry for `DOCUMENTS_PROVIDER`, so Android 11+ lets the app see those providers; no permission is added. The page gets only `kept_by` (a name) per target and asks to open the app by target id; it never sees an address (ADR-0029). After a round that wrote, pull-to-sync says "Saved to <app> on this phone" with the button, not the green "Synced.".

## Consequences
+ The status no longer claims an upload that has not happened; the user has the one action that works.
+ No account, no token, no new permission.
- The app cannot know when the upload has happened; the message stays until the next pull.
- The sync icon's tooltip is unchanged; only the Sync screen and pull-to-sync carry the note.
- Option 3 stays open for later.
