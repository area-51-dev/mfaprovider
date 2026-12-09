# ADR-0042: Device counts in the sync file (how many sync, how many are current)

- Status: rejected (2026-12-06: it does not tell a device whether the cloud has the file, which was the purpose)
- Date: 2026-12-06
- Related tasks: TASK-0052

## Context
The user asked for metadata in the sync file about how many devices sync with it and how many have the latest state, "maybe 2 bitwise fields". The file records no devices today. Reads leave no trace: a device that reads the latest file and has nothing to add writes nothing, so "has the latest" cannot be known without an extra write. The file's header is plain text; the body is encrypted.

## Options considered
1. Two plain 64-bit masks (joined, current) in the header. Cheap, but anyone who can read the cloud folder learns the number of devices and their activity; and two devices that join at once can claim the same bit with no way to notice.
2. The same two masks inside the encrypted body, with a slot table (slot → random device token) so a collision is noticed and the later device takes another slot. Up to 64 devices.
3. A list of device tokens with the revision each last confirmed, no masks. No limit and no collisions, a few bytes per device; counts are derived.

## Decision (proposed)
Option 2 keeps the shape the user asked for; option 3 is simpler and robust. Recommendation: option 2 inside the body, as an optional field (no version bump, older devices keep it as an unknown extra), with these rules:
- `joined`: a device sets its bit when it first writes; merging two copies ORs them.
- `current`: a new revision starts from the writer's bit plus the bits of every copy it merged (it has their content); merging ORs.
- A device that merged someone's newer file and has nothing of its own to add writes one small acknowledgement, only when its bit is clear and the round was automatic or manual; it never writes just for counts when its bit is already set.
- The numbers are shown on the Sync screen as "3 devices, 2 have the latest" and are a lower bound: a device that has not written since cannot be counted, and a cloud app's upload delay (observed with OneDrive) makes them lag.

## Consequences
+ A person sees whether the phone has really caught up, without opening each device.
- More writes (the acknowledgements), on a provider where writes are slow and conflict-prone.
- Counts can be stale; the wording must say "at least".
- A removed or reinstalled device leaves its bit set until a "forget this device" action exists (not part of this decision).
