# Move the engine crates from `components/` to `src/`

## Intent

Separate the Servo engine crates from the rest of the repository by putting
them under a top-level `src/` directory, ahead of adding this fork's own code
(a browser application at `ports/browser`).

## Goals

- Every crate under `components/` lives at the same relative path under `src/`
  (`src/script`, `src/layout`, `src/servo`, `src/shared/...`).
- File history follows the move (`git mv`).
- The build tooling, lint configuration, CI and documentation refer to `src/`.

## Non-goals

- Moving `ffi/`, `support/`, `python/`, `tests/`, `etc/`, `third_party/`,
  `mach` or the top-level configuration files.
- Renaming crates or changing any code behaviour.
- Editing upstream Web Platform Tests files or expectation data that merely
  mention `components/`.

## Approaches

1. **Crates directly under `src/`** (chosen). One rename, the shallowest
   layout, and paths between crates stay unchanged relative to each other.
2. `src/components/`. Keeps the old directory name but only adds a level of
   nesting.
3. Move all of Servo, tooling and tests included, under `src/`. Rejected by
   the maintainer in favour of moving only the engine crates.

## Constraints

- Branches from `feature/spacey-js-engine` (PR #1), which edits files under
  `components/script`. Gets its own pull request into `develop` after PR #1.
- Each later merge from `upstream/main` has to follow this rename. New
  upstream crates arrive under `components/` and need moving by hand.

## Verification

- `cargo metadata` resolves the workspace with an unchanged `Cargo.lock`.
- `./mach test-tidy` (file checks) and `./mach test-scripts` pass.
- No `components/` paths remain outside Web Platform Tests data.
- CI on the pull request performs the actual compile.
