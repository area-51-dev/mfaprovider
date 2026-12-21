# Repository settings that protect a release

None of this is in the code: it is set once by the owner in GitHub (Claude cannot change it, and the settings are not part of the repository). The code side of the same protection is in `.github/workflows/release.yml`: a release is only built from a **tag on `main` whose CI run (all tests, lint, audits) passed**, the signing key is only given to the `sign` job, and every action is pinned.

Menu names move around now and then; the first words of each path are what to look for.

## 1. Who can start a release: a tag ruleset
**Settings, Rules, Rulesets, New ruleset, New tag ruleset.**
- Name: `release tags`. Enforcement: **Active**.
- Target tags: **Include by pattern** `v*`.
- Rules: tick **Restrict creations**, **Restrict updates**, **Restrict deletions**.
- **Bypass list:** add the **Repository admin** role (that is you). Without a bypass nobody, you included, can create the tag.

A tag starts the release build and unlocks the signing key, so who can push one is the most important door.

## 2. What can change `main`: a branch ruleset
**Settings, Rules, Rulesets, New ruleset, New branch ruleset.**
- Name: `main`. Enforcement: **Active**. Target: **Include default branch**.
- Rules: **Restrict deletions**, **Block force pushes**.
- Leave "Require a pull request" and "Require status checks" **off** while you are the only developer and push to `main` yourself: they would reject your direct pushes. The release is still safe, because the workflow refuses a tag whose commit has no green CI run. Turn them on when a second person joins.

## 3. What Actions may do: **Settings, Actions, General**
- **Actions permissions:** *Allow owner, and select non-owner, actions and reusable workflows*, with *Allow actions created by GitHub* ticked **and the four other actions our workflows use listed under "Allow specified actions and reusable workflows"**: `pnpm/action-setup@*, dtolnay/rust-toolchain@*, Swatinem/rust-cache@*, EmbarkStudios/cargo-deny-action@*`. Without that list GitHub refuses to start every workflow ("startup failure", no job runs, no message). Every action is pinned to a commit and Dependabot keeps them current; when a workflow starts using a new action, add it here first.
- **Fork pull request workflows from outside collaborators:** *Require approval for all outside collaborators*.
- **Workflow permissions:** *Read repository contents and packages permissions*. Leave **Allow GitHub Actions to create and approve pull requests** unticked.

## 4. The signing key: **Settings, Environments, release**
- **Deployment branches and tags:** *Selected branches and tags*: branch `main`, tag `v*`.
- **Environment secrets** (not repository secrets): the four `ANDROID_*` secrets (`docs/release.md`, step 3). Delete any repository secret with the same name.
- **Required reviewers** is optional. Without it a run from `main` or a `v*` tag signs by itself; with it every signing run waits for you. GitHub offers reviewers for public repositories on every plan, and for private ones only on paid plans; if your name is not accepted, check that the repository is public or skip it: the branch and tag rules above are the protection that matters.

## 5. Finding problems early: **Settings, Advanced Security** (or *Code security*)
Turn on, all free for a public repository:
- **Dependency graph**, **Dependabot alerts**, **Dependabot security updates** (`.github/dependabot.yml` already asks for weekly version updates).
- **Secret scanning** and **Push protection** (refuses a push that contains a key or token).
- **Private vulnerability reporting** (`SECURITY.md` tells people to use it).
- **Code scanning, CodeQL default setup:** accept the languages it offers (JavaScript/TypeScript, GitHub Actions, and Rust if listed).

## 6. The account
- Two-factor authentication on your GitHub account, with a hardware key or authenticator app (an organisation can require it: **Organisation settings, Authentication security**).
- **Settings, Collaborators and teams:** nobody you do not need. **Settings, Deploy keys / Webhooks / GitHub Apps:** nothing you do not recognise. No personal access tokens kept for this repository.

## Checking it
After setting this up, try as yourself: pushing a tag `vtest` from a branch other than `main` must fail, and the `release` Environment's secrets must not be listed under *Settings, Secrets and variables, Actions*.
