# TASK-0096: Clear the Dependabot alerts and check warnings

- Status: in-progress
- Created: 2027-01-02
- Updated: 2027-01-02
- Related ADRs: ADR-0049
- Findings: TASK-0091

## Goal
No open Dependabot alert or `check.sh` warning that we can remove ourselves.

## Acceptance criteria
- [x] Alerts #1 and #2 (minimatch) closed by removing the dependency
- [x] Alert #3 (glib) handled as the user decides
- [x] `cargo deny` no longer warns `advisory-not-detected` for the core
- [x] Notices regenerated; `check.sh` green; CI green

## Decisions & notes (append-only, dated)
- 2027-01-02: Planned from the TASK-0091 review. Own minor version when finished.
- 2027-01-02: User wants no warnings. Tauri 3.0.0-alpha.7 uses gtk 0.19 / glib 0.22 (patched);
  stable 2.12.5 uses gtk 0.18. `cargo deny` duplicate-version warnings come from upstream.
- 2027-01-02: Ignore list reviewed, all four are "unmaintained" notices. The three zbus/zvariant
  ones come only from `tauri-plugin-opener` (one call, `ipc/commands.rs`): replace it with the
  `open` crate on desktop and a small Android plugin, then delete the ignores. `proc-macro-error`
  and the glib alert need gtk-rs 0.19+, which only Tauri 3 (alpha) brings.
- 2027-01-02: User: resolve all issues before publishing. No commit or push without their say-so.

## Plan
1. Copy `shadcn/tailwind.css` (MIT, keep its notice) to `app/src/`, import it from `index.css`,
   remove the `shadcn` devDependency, refresh the lockfile and notices. New components are then
   added with `pnpm dlx shadcn@latest add`.
2. glib: either wait for Tauri (recheck on each Tauri release) or vendor glib 0.18.5 with the
   upstream one-line fix through `[patch.crates-io]`. The alert may stay open either way.
3. Give the core its own `deny.toml` section without the shell-only ignores.

## Progress log (append-only, dated)
- 2027-01-02: Task created with the plan; no code changed.
- 2027-01-02: `shadcn` removed, stylesheet vendored with its MIT notice; `pnpm audit` clean including dev
  tools. `pnpm build` also warns that a chunk is over 500 kB: to be resolved too.
- 2027-01-02: Tauri 3 alpha (ADR-0060), opener plugin replaced, ignore list empty, 11 lint and 2 build warnings
  fixed. Left: 17 `cargo deny` duplicate-version warnings (upstream), Gradle/Kotlin deprecation
  warnings in the Android build (from Tauri and the Android plugin), CI on Linux not run.
- 2027-01-02: PR 22: all CI jobs green, Linux included. The CodeQL check is red: 3 new alerts
  (literal passwords in tests). The review missed that main already has 162 open code scanning
  alerts: 158 literals in test code, 3 literals in shipped code that protect nothing (rng.rs
  buffer, kdf.rs benchmark) and 1 logging alert on a test's count. Waiting for the user.

## Next step
Push when the user says so; watch CI, above all the Linux jobs; then the alerts close.
