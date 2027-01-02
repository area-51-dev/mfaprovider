# ADR-0058: Android icon fetching would need the INTERNET permission, which is not a per-use choice

- Status: proposed (records a deferred decision; the user will decide later)
- Date: 2027-01-02
- Related tasks: none yet (follow-up to TASK-0088, done); related ADRs: 0057 (accepted, desktop-only fetch), 0056 (proposed, update check)

## Context
ADR-0057 gives every account and folder an uploaded icon, plus an opt-in, desktop-only fetch of an entry's own website favicon. Phones never fetch: Android release builds carry no `INTERNET` permission (the threat model's F-02 fix), and an icon seen on a desktop reaches a phone through sync. The user asked whether the internet permission could be made optional so a person could "select it when they wish to fetch the icons" — i.e. let the phone fetch too, with the person choosing at the moment they want an icon. This ADR records the findings so that decision can be made later; nothing is changed here.

## Findings (the technical crux)
- Android's `INTERNET` is a **normal** permission. Normal permissions are granted silently at install; the OS never shows the person a prompt and the app cannot request one later. Only **dangerous** permissions (camera, location, microphone) have a runtime "may I?" moment. So there is no "select it when I wish to fetch" for `INTERNET`: the manifest declares it or it does not, fixed at build time.
- That is the desktop/Android asymmetry. Desktop has no permission gate, so ADR-0057's Settings toggle plus a per-press button is a real, enforceable choice. Android's gate is all-or-nothing at install and cannot be made per-use.
- The fetch code itself is portable, and is not the obstacle: the SSRF guards in `ipc/favicon.rs` are platform-independent, and `reqwest` is already in Tauri's dependency tree on Android (mobile-only). The barrier is the permission and the posture it changes, not the code.

## Options considered
1. **Keep the status quo (ADR-0057).** No `INTERNET` on phones; phones never fetch; desktop fetches opt-in and sync carries icons to phones. On a phone the choice becomes "upload an icon, or fetch it on a desktop." No posture change, no new decision to enforce.
2. **Add `INTERNET` to the main release build and let the app's own toggle gate the behaviour.** The capability is then always present; the toggle and button only control when the app uses it. This undoes the F-02 fix and the privacy page's "does not request the internet permission" promise, and needs a superseding ADR for 0057 (accepted, and its refusal of this is immutable), plus threat-model and privacy rewrites and a Play data-safety declaration later. The person chooses via the toggle, but the app can reach out regardless of it — a security reviewer would say so.
3. **Ship two APK variants, one with and one without `INTERNET`.** The person chooses at install — but only by sideloading. Play cannot offer two permission variants to one user (multiple APKs are by ABI, density or API level, not permission), so Play users get whichever one we ship, which defeats the purpose for most people, and it doubles the release artifacts and maintenance.

## Decision
None yet — the user deferred ("I'll decide on the internet access later"). The author's recommendation is option 1 (keep the status quo). Option 2 is the only path that lets a phone fetch, and it reverses a security decision accepted on 2027-01-01, so it should not be taken lightly. Option 3 is not recommended.

## Consequences
- If option 1 stands: nothing changes; ADR-0057 remains; icons reach phones through sync.
- If option 2 is chosen: supersede ADR-0057 (and align ADR-0056's "no network permission on Android" for the update check), rewrite the threat model's F-02 and the site's privacy page, and accept that the app holds the network capability whether or not the toggle is on.
- If option 3 is chosen: a dual release pipeline, with the Play Store constraint above.