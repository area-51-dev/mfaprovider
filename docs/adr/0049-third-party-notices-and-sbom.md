# ADR-0049: Third-party notices and SBOM come from our own script, not extra tools

- Status: accepted
- Date: 2026-12-20
- Related tasks: TASK-0066

## Context
Shipping needs two lists of what is inside the app: the licence texts of every bundled component (AGPL obliges us to pass the notices on; F-21) and a software bill of materials (CycloneDX) for people who audit what they install. Rust crates and npm packages both count.

## Options considered
1. `cargo-about` and `cargo-cyclonedx` for Rust, `@cyclonedx/cyclonedx-npm` for npm. Standard, but three more tools to install and trust in the release workflow; the npm one expects the npm layout, not pnpm's, and `pnpm sbom` does not exist in our pnpm.
2. One small Node script (`scripts/supply-chain/`) that reads `cargo metadata` and `pnpm list` and writes both outputs.

## Decision
Option 2. Both outputs come from the same list of components: the shell's normal (non-dev, non-build) Rust dependencies, and the production npm dependencies. Licence texts are the LICENSE/COPYING/NOTICE files found in each package, written once per distinct text. The notices file is committed as `app/src/features/about/third-party-notices.txt` and shown from About, loaded only on request, so it works the same on Windows, Linux and Android with no extra bundle resource. CI and the release workflow fail when the committed file differs from what the script produces. The CycloneDX 1.5 file lists the components with package URL and licence expression, but not the dependency graph; it is attached to the release.

## Consequences
- No new third-party tool or action in the release path; the script has its own tests.
- Changing a dependency means re-running `node scripts/supply-chain/cli.mjs notices` and committing the result (CI says so).
- The Rust list covers every target platform at once (a superset of what any one installer holds). Build-only crates are left out.
- The SBOM has no dependency graph. If an auditor needs one, switch the SBOM part to option 1 and keep the notices.
- About 40 crates (mostly `objc2-*`, `ndk-*`, `webview2-com-*`) are published without a licence file. They are listed in their own section of the notices ("Components that ship no licence file") with the licence they name; the text of that licence is not reproduced for them. Revisit before 1.0 if a lawyer wants the standard texts added.
- The output is sorted by code unit, not by locale, so every machine writes the same file.
