# Contributing to Satellite

Satellite, developed in [quinnjr/satellite](https://github.com/quinnjr/satellite), is a
**fork** of [Servo](https://github.com/servo/servo), a web
browser engine written in Rust. It is developed separately from the Servo
project and isn't affiliated with or endorsed by it. Satellite is an AI-assisted
fork: much of its code is written with AI coding agents (see
[AI-assisted contributions](#ai-assisted-contributions)).

## Where contributions go

- Open issues and pull requests **only** on
  [quinnjr/satellite](https://github.com/quinnjr/satellite).
- **Do not** open issues or pull requests on `servo/servo` for work done in this
  fork. Upstream has its own process and policies. See the
  [Servo Book](https://book.servo.org/contributing/getting-started) if you
  want to contribute to Servo itself.
- Changes from `servo/servo` are merged into this fork from time to time
  (see [Syncing with upstream](#syncing-with-upstream)).

## Getting set up

```sh
git clone https://github.com/quinnjr/satellite.git
cd satellite
git remote add upstream https://github.com/servo/servo.git
git remote set-url --push upstream DISABLED   # upstream is fetch-only
git flow init -d                               # main / develop, default prefixes
scripts/bootstrap.sh
cargo test -p satellite-git-hooks                   # installs the git hooks
```

Leave this main checkout on `develop` and don't edit files in it. All work
happens in worktrees (see [Working in worktrees](#working-in-worktrees)).

See the [README](README.md) for per-platform prerequisites and the
[Servo Book](https://book.servo.org/building/building.html) for detailed build
instructions.

## Branching model: git-flow

This fork uses [git-flow](https://nvie.com/posts/a-successful-git-branching-model/)
exclusively.

| Branch | Branches from | Merges into | Purpose |
|--------|---------------|-------------|---------|
| `main` | — | — | Released, production-ready history |
| `develop` | `main` | — | Integration branch for the next release |
| `feature/<name>` | `develop` | `develop` | New work |
| `bugfix/<name>` | `develop` | `develop` | Non-urgent fixes |
| `release/<version>` | `develop` | `main` and `develop` | Release preparation, then tagged |
| `hotfix/<version>` | `main` | `main` and `develop` | Urgent fixes to a release, then tagged |

- Never commit directly to `main` or `develop`.
- Pull requests for `feature/*` and `bugfix/*` branches target `develop`.
- Only `release/*` and `hotfix/*` branches merge into `main`.

## Working in worktrees

Always work in a [git worktree](https://git-scm.com/docs/git-worktree), one per
branch. Never edit files or switch branches in the main checkout. Several
people and AI sessions may use the same clone at once, and a shared checkout
mixes their uncommitted changes together.

Worktrees live only in the `.worktrees` directory at the root of the main
checkout, named after the branch without its prefix. Git ignores that
directory.

**Start work.** From the main checkout, create the git-flow branch and its
worktree together:

```sh
git fetch origin
git worktree add -b feature/my-change .worktrees/my-change origin/develop
cd .worktrees/my-change
```

The JavaScript engine, [Spacey](https://github.com/quinnjr/spacey), is a git
dependency of `src/js`, and `Cargo.lock` pins its commit. Cargo fetches it on
the first build. To move Satellite to the latest commit on Spacey's `develop`,
run `cargo update -p spacey-satellite`. To build against a local Spacey checkout
while working on both, add a patch to your own cargo config
(`$CARGO_HOME/config.toml`, by default `~/.cargo/config.toml`), not to the
repository's `.cargo/config.toml`:

```toml
[patch."https://github.com/quinnjr/spacey"]
spacey-satellite = { path = "/path/to/spacey/crates/spacey-satellite" }
```

Use `bugfix/<name>` for fixes, and branch `hotfix/<version>` from `origin/main`.
Don't use `git flow feature start`. It switches the branch of the checkout you
are in.

**Build, test, and commit inside the worktree.**

```sh
scripts/build.sh --dev
# ...edit, test, commit...
git push -u origin feature/my-change
# open a PR against develop on quinnjr/satellite
```

Each worktree has its own `target/` directory, so the first build in a new
worktree is a full build. Use `scripts/check.sh` when you only need a quick check.

**Clean up** once the pull request is merged. From the main checkout:

```sh
git worktree remove .worktrees/my-change
git branch -d feature/my-change
git pull                      # update develop
```

If `git branch -d` says the branch is not fully merged, the main checkout is not
on an up-to-date `develop`. Pull first, then try again.

If the main checkout has uncommitted changes you didn't make, leave them alone.
Don't stash, commit, or revert them.

## Commits and pull requests

- Write commit messages in [Conventional Commits](https://www.conventionalcommits.org/),
  checked by commitlint (`commitlint.config.mjs`) on every pull request:
  `type(scope): short imperative summary`, for example
  `fix(script): validate custom element names` or `feat(layout): ...`. The
  type is one of `feat`, `fix`, `docs`, `style`, `refactor`, `perf`, `test`,
  `build`, `ci`, `chore` or `revert`; the scope is the component (`script`,
  `layout`, `net`, ...). Keep the summary lowercase, with no trailing period,
  and the whole header within 100 characters. Mark a breaking change with `!`
  after the scope and a `BREAKING CHANGE:` footer. To check your branch
  before pushing, run
  `npx -p @commitlint/cli@21 -p @commitlint/config-conventional@21 commitlint --from origin/develop`.
- Sign off every commit for the
  [Developer Certificate of Origin](https://developercertificate.org/)
  (`git commit -s`).
- Fill in the [pull request template](PULL_REQUEST_TEMPLATE.md). Include a
  description, a `Testing:` line, and a `Fixes: #NNNN` line when the PR
  closes an issue in this fork.
- Keep pull requests focused. Don't mix in unrelated refactors or reformatting.
- Add an entry to the "Unreleased" section of [CHANGELOG.md](CHANGELOG.md) for
  any change that users, embedders, or contributors would notice. Internal
  refactors and test-only changes don't need one.

## Git hooks

[cargo-husky](https://github.com/rhysd/cargo-husky) installs the hooks in
`.cargo-husky/hooks` into `.git/hooks`:

| Hook | Checks |
|------|--------|
| `pre-commit` | Formatting, as `scripts/lint.sh` does: `cargo fmt --check` and `taplo fmt --check` |
| `commit-msg` | A `Signed-off-by:` line, and commitlint with `commitlint.config.mjs` (needs `npx`; skipped with a warning without it) |
| `pre-push` | `scripts/check.sh` |

Install them from the main checkout, which holds the `.git` directory every
worktree shares, so one install covers all of them:

```sh
cargo test -p satellite-git-hooks
```

`satellite-git-hooks` (`support/git-hooks`) is an empty crate that depends on
cargo-husky, so this builds almost nothing. Running it in a worktree only
prints a cargo-husky warning: cargo-husky does not follow a worktree's `.git`
file. cargo-husky copies the hooks once, when its build script runs, so after
the files in `.cargo-husky/hooks` change, reinstall from an up-to-date main
checkout with
`cargo clean -p cargo-husky && cargo test -p satellite-git-hooks`.

Skip the hooks for one command with `--no-verify`.

## Before opening a pull request

```sh
scripts/fmt.sh          # format Rust and TOML
scripts/lint.sh         # check formatting and run clippy (warnings are errors)
scripts/test-unit.sh    # unit tests (use -p <crate> to narrow)
```

On Windows, use the PowerShell versions (`scripts\fmt.ps1` and so on), which
take the same flags. If you change a script, change both versions, and run
`bash scripts/tests/run.sh` and `pwsh scripts/tests/run.ps1`.

- This fork builds the engine as a library. servoshell has been removed, so the
  Web Platform Tests can't be run here. `satellite-chrome` in `chrome/` is an
  experimental egui browser window for trying the engine by hand.
- Don't edit `tests/wpt/tests/`. It mirrors upstream WPT. Put fork-specific
  tests in `tests/wpt/mozilla/tests/`.
- Follow the [Servo style guide](https://book.servo.org/contributing/style-guide.html).
  New source files need the MPL 2.0 license header.

## Syncing with upstream

Upstream changes come into `develop` through a feature branch, never straight
into `main`:

```sh
git fetch upstream
git fetch origin
git worktree add -b feature/sync-upstream-YYYY-MM-DD \
    .worktrees/sync-upstream-YYYY-MM-DD origin/develop
cd .worktrees/sync-upstream-YYYY-MM-DD
git merge upstream/main          # resolve conflicts, build, test
git push -u origin feature/sync-upstream-YYYY-MM-DD
# open a PR against develop on quinnjr/satellite
```

Upstream keeps the engine crates in `components/`. This fork keeps them in
`src/`. Git follows the rename when merging, but a crate that is new upstream
arrives under `components/`. Move it to `src/` and add it to the workspace
`Cargo.toml` as part of the sync.

## AI-assisted contributions

AI coding agents working in this repository must follow [AGENTS.md](AGENTS.md).
The human who opens a pull request is responsible for reviewing, testing, and
understanding every change in it.

## Governance, code of conduct, and security

- The maintainer makes the final call on every change. See
  [GOVERNANCE.md](GOVERNANCE.md) for how decisions are made.
- This fork follows the [Code of Conduct](CODE_OF_CONDUCT.md).
- Report security issues in this fork privately through
  [GitHub security advisories](https://github.com/quinnjr/satellite/security/advisories/new).
  Don't file public issues for them.

## License

All code in this repository is licensed under the
[Mozilla Public License 2.0](LICENSE).

- **Existing files** from upstream Servo keep their current header. Don't add a
  copyright line to them. Under the MPL, changes you make to them stay MPL 2.0.
- **New files** created in this fork use the MPL 2.0 header with a copyright
  line for Joseph Quinn, for example in Rust:

  ```rust
  /* Copyright (c) 2026 Joseph Quinn
   *
   * This Source Code Form is subject to the terms of the Mozilla Public
   * License, v. 2.0. If a copy of the MPL was not distributed with this
   * file, You can obtain one at https://mozilla.org/MPL/2.0/. */
  ```

  and in TOML or shell:

  ```sh
  # Copyright (c) 2026 Joseph Quinn
  #
  # This Source Code Form is subject to the terms of the Mozilla Public
  # License, v. 2.0. If a copy of the MPL was not distributed with this
  # file, You can obtain one at https://mozilla.org/MPL/2.0/.
  ```

  Use the year the file was created. No tool checks the header.
