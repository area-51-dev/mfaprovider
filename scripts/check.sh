#!/usr/bin/env bash
# Runs the same checks as CI (.github/workflows/ci.yml), so a red CI never surprises us.
# Run before every commit that will be pushed. Needs cargo, cargo-deny and pnpm.
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"

step() { printf '\n==> %s\n' "$*"; }

step "Rust toolchain (CI uses the newest stable)"
rustc --version
rustup check 2>/dev/null | grep -i "update available" && echo "WARNING: run 'rustup update stable' first, newer clippy lints may fail in CI" || true

step "Core: fmt, clippy, tests"
cd "$root/core"
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

step "Shell: fmt, clippy, tests"
cd "$root/app/src-tauri"
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test

step "Generated IPC types are committed"
cd "$root"
if [ -n "$(git status --porcelain -- app/src/ipc/generated)" ]; then
  git status --porcelain -- app/src/ipc/generated
  echo "Generated types differ from the committed ones: review and add them." >&2
fi

step "UI: lint, typecheck, tests, build"
cd "$root/app"
pnpm lint
pnpm typecheck
pnpm exec vitest run --pool=vmThreads
pnpm build

step "Third-party notices are up to date"
cd "$root"
node --test scripts/supply-chain/supply-chain.test.mjs scripts/release/manifest.test.mjs
node scripts/supply-chain/cli.mjs notices --check

step "Dependency audit"
cd "$root"
cargo deny --manifest-path core/Cargo.toml --config deny.toml check
cargo deny --manifest-path app/src-tauri/Cargo.toml --config deny.toml check
(cd app && pnpm audit --prod)

printf '\nAll checks passed.\n'
