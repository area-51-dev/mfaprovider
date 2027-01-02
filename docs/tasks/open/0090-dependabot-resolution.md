# TASK-0090 — Resolve (not silence) the Dependabot backlog

Status: done (pending final CI confirmation)
Created: 2027-01-02
Version: — (maintenance; no version bump)

## Context
The user directive (2027-01-02): "i don't want any warning/ red flags to be silenced; but rather resolved."
17 Dependabot PRs were closed as "backlog cleanup" (plus windows-core #1 with a compatibility
comment). Closing made the PRs vanish without applying the updates — that is silencing. This task
resolves them: apply each sound bump properly (notices regenerated, verified, committed), and give
the genuinely-blocked one (windows-core) a real resolution path.

Findings so far:
- `cargo deny check advisories` is clean on both manifests → none of these PRs are security-critical;
  they are currency bumps.
- windows-core #1 (0.62.2 → 0.101.0) is proven unfixable as a lone bump (E0277/E0599, two windows-core
  versions). Real resolution = coordinated tauri/wry/webview2-com upgrade or a documented exception.

## Plan
- [x] Inventory each closed PR: what it changes, does the branch still exist, is it superseded.
- [x] Apply the sound Rust bumps (regenerate third-party notices, verify build).
- [x] Apply the npm bumps (lockfile + verify lint/typecheck/test/build).
- [x] Apply the GitHub Actions bumps (workflow files + CI verification).
- [x] windows-core: record the real resolution path (coordinated upgrade vs documented exception).
- [x] Run scripts/check.sh, commit, push, report CI.

## Next step
Done pending the final CI run on ebf0b2c. getrandom 0.4.4 was applied directly on main (ebf0b2c)
and PR #4 closed as superseded — no open Dependabot PRs remain. The one proposal NOT applied is
windows-core #1 (proven unfixable as a lone bump; rationale recorded in docs/threat-model.md).

## Progress
- 2027-01-02: task created; inventory started.
- 2027-0090 inventory: all 19 closed PRs are currency bumps (cargo deny advisories clean on both
  manifests). Lockfile-only PRs (#21,20,19,18,10,8,6,3) are stale/superseded — resolved by applying
  the newest version on current main instead of resurrecting dead branches.
- Rust bumps applied + verified: core lockfile (zip 9.10.1, zune-jpeg 0.5.19/zune-core 0.5.6,
  thiserror 2.0.24, sha2 0.11.3); app (direct sha2 0.10→0.11.1 unifying the duplicate, zip 9.10.1,
  zune-jpeg 0.5.19, thiserror 2.0.24). `cargo check` + full test suites green (core 622, app 319).
  Notices regenerated for both lockfiles; `notices --check` + supply-chain tests (5) pass.
  NOTE: app keeps sha2 0.10.9 transitively via tauri-codegen 2.7.4 (inherent to tauri 2.12.5; the
  direct dep is unified at 0.11.1). windows-core #1 remains the one genuinely-blocked bump.
- npm bumps applied + verified: vite 8.4.4, jsdom 31.3.0, @types/react 19.3.4,
  @fontsource-variable/geist 5.3.1, @types/node 26.6.12 (major 24→26). lint/typecheck/build green;
  545 vitest tests pass. The 3 unhandled vitest errors (HTMLMediaElement.play, a pointer event in
  EntryList.folders.test) were confirmed pre-existing by stashing the bumps and re-running — not
  caused by jsdom 31.3.0.
- GitHub Actions bumps applied: checkout 4.4.0→7.0.1, pnpm/action-setup 4.4.0→6.1.1,
  setup-node 4.4.0→7.2.0, setup-java 4.9.1→6.3.0, upload-artifact 4.6.2→7.0.2 (SHAs match
  Dependabot's proposals exactly). Breaking-change review: checkout v5's pull_request_target
  default change does not apply (repo uses push/pull_request); setup-node v5 auto-cache only
  triggers with a packageManager field (app has none, explicit cache: pnpm stays); upload-artifact
  v5–v7 are Node-24 runtime bumps with unchanged inputs; setup-java v6.3 problem-matcher opt-in is
  a UX change; pnpm/action-setup v6 still honours `version: 10` and is still maintained (the
  "successor" pnpm/setup is a different action). CI job exercises four of the five on push;
  upload-artifact runs only on release and was reviewed by input compatibility.
- Pre-existing red flag resolved (not silenced): the 3 unhandled vitest errors (HTMLMediaElement
  .play "Not implemented" ×3, and "No active pointer" from the drag tests) were failing check.sh
  before any bump. Fixed in app/src/test/setup.ts: a pointer-capture polyfill (jsdom lacks
  setPointerCapture, so pointerup on a captured element threw) and resolving play()/pause() stubs
  (a muted autoplaying camera preview resolves in a real browser). Suite now runs 545 tests with
  zero errors.
- `scripts/check.sh` exit 0 ("All checks passed"): notices regenerated for both lockfiles + the
  npm tree (csstype 3.2.4 arrived with @types/node 26), supply-chain tests pass, cargo deny both
  manifests clean, pnpm audit --prod clean.
- windows-core resolution recorded in docs/threat-model.md (Dependency audit exceptions, following
  the glib precedent): staying at 0.62 is a coordination constraint, not an advisory exception; the
  bump lands only with a Tauri/wry/webview2-com upgrade. Committed d5bf59d.
- Committed 220c325 (all bumps + test-setup fixes) and d5bf59d (threat model); pushed; CI checked.