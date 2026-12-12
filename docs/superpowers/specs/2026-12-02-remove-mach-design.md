# Replace mach with bash scripts

Date: 2026-12-02. Branch: `feature/remove-mach` (worktree `../servo-worktrees/remove-mach`).

## Intent

Satellite should have no Python tooling. Today every build, check, lint and test
goes through `./mach`, a Python command runner inherited from Servo that needs
`uv`, a virtualenv, and about 3,000 lines of Python plus a vendored framework.
Replace it with small bash scripts in `scripts/`, and delete the Python.

## Goals

- `scripts/*.sh` cover build, check, clippy, fmt, lint, unit tests, docs,
  clean and bootstrap.
- No Python source that a developer runs or maintains remains in the repo,
  outside the bindings generator and vendored/third-party trees.
- `uv`, the virtualenv, `pyproject.toml`, `uv.lock` and `.python-version` are gone.
- CI, `AGENTS.md`, `CONTRIBUTING.md`, `README.md`, `docs/` and `CHANGELOG.md`
  describe the scripts, not mach.

## Non-goals

- A Python-free *build*. Two build scripts still run a system `python3`:
  `components/script_bindings/build.rs` (the WebIDL bindings generator, about
  21,000 lines of Python including the vendored parser) and Stylo's
  `style/build.rs` (an external git dependency). Porting the generator to Rust
  is a possible follow-up project. Forking Stylo is not planned.
- Android and OpenHarmony support in the scripts.
- Windows CI.

Amended during implementation, at the user's request: each script also has a
PowerShell (`.ps1`) version with the same flags, so Windows is supported
again. `bootstrap.ps1` does what mach's Windows bootstrap did (winget
packages and GStreamer; not MozTools, which the user said isn't needed). See the PS1 rulings in the ledger and the
commit "build: Add PowerShell versions of the scripts".
- Feature parity with every mach flag.

## Anti-goals

- A bash rewrite of the tidy linter. The user decided to cut it instead.
- One large dispatcher script. Each script must be readable on its own.
- Silently changing what gets compiled: the default feature set and manifest
  path must match what mach passes today.

## Constraints

- git-flow and worktree rules in `AGENTS.md` apply. DCO sign-off on commits.
- New files carry the fork license header (`#` comments for shell).
- `components/script_bindings/codegen/` and `components/script_bindings/third_party/`
  stay. The generator imports only the standard library and the vendored
  `WebIDL` and `ply`, so a plain `python3` is enough.
- `tests/wpt/` is not touched, including the Python files inside it.
- Don't change `Cargo.lock` or dependency versions.

## Approaches

1. **`scripts/` directory, one script per command, with a shared
   `scripts/lib/env.sh`.** Short, readable files; CI calls them directly.
   Several files share one helper. **Chosen by the user.**
2. A single `./x` dispatcher. Closest to mach's feel, but becomes one long
   file with a big `case` statement.
3. Cargo aliases in `.cargo/config.toml` plus scripts for bootstrap and lint
   only. Least code, but aliases cannot do conditional setup (the crown
   toggle, locating GStreamer on macOS), so behaviour would be lost.

## Decided by the user

- The goal is no Python (tooling); a build-time `python3` is accepted for now.
- Layout: approach 1.
- Lint is exactly `cargo fmt --check`, `clippy`, and `taplo`. No license
  header, WebIDL, lockfile, spec-link, shell or `cargo deny` checks.
- Clippy runs with `-D warnings`.

## Design

### Scripts

All scripts are `#!/usr/bin/env bash` with `set -euo pipefail`, resolve the
repository root from their own location so they work from any directory, and
pass unrecognised arguments through to cargo.

| Script | Replaces | Behaviour |
|---|---|---|
| `scripts/lib/env.sh` | `command_base.py` | Sourced, not executed. Sets up the environment and provides the shared argument parsing and the `cargo` invocation helper described below. |
| `scripts/build.sh` | `mach build` | `cargo build --timings` for the `satellite` crate. |
| `scripts/check.sh` | `mach check` | `cargo check`. |
| `scripts/clippy.sh` | `mach clippy` | `cargo clippy ... -- -D warnings`, always. |
| `scripts/fmt.sh` | `mach fmt` | `cargo fmt --all` and `taplo fmt`. |
| `scripts/lint.sh` | `mach test-tidy` | `cargo fmt --all -- --check`, `taplo fmt --check`, then `scripts/clippy.sh`. Runs all three and fails if any failed. |
| `scripts/test-unit.sh` | `mach test-unit` | `cargo nextest run` over the same package list mach uses (every `tests/unit/<name>` as `<name>_tests`, plus the self-contained crate list from `testing_commands.py`), `--no-fail-fast`. `-p <crate>` narrows to one. `--doc` switches to `cargo test --doc`. `--nextest-profile <p>` is passed on. |
| `scripts/doc.sh` | `mach doc` | `cargo doc --lib --keep-going`, then copies `etc/doc.servo.org/*` into `target/doc`. |
| `scripts/clean.sh` | `mach clean` | `cargo clean`. |
| `scripts/bootstrap.sh` | `mach bootstrap` | See below. |

### Shared behaviour (`lib/env.sh`)

Carried over from mach, because builds depend on it:

- `--manifest-path components/servo/Cargo.toml` unless the caller gives one.
- Default features, unless the caller passes `-p`:
  `background_hang_monitor bluetooth default_web_features gamepad testbinding media-gstreamer`.
  `--features "a b"` adds to the list. `--no-media` drops `media-gstreamer`.
- Profile: `--dev` / `-d` (default), `--release` / `-r`, `--profile <name>`.
- `--use-crown`: sets `CARGO_BUILD_RUSTC=crown` and adds the `crown` feature;
  errors if `CARGO_BUILD_RUSTC` is already set to something else.
- `LSAN_OPTIONS` gets the suppression file in `support/`.
- macOS: if the GStreamer framework is installed, its `bin` goes first on
  `PATH` and its `lib` on `DYLD_FALLBACK_LIBRARY_PATH`.
- `--locked`, `-j`, `-v` and anything else go straight to cargo.

Dropped: `.servobuild` config file, sanitizer builds, code-coverage builds,
`--debug-mozjs`, frame-pointer/profiling flags, cross-compilation targets,
Visual Studio detection, the automatic nix-shell re-exec, build notifications.
Anyone who needs these sets `RUSTFLAGS` or passes cargo arguments directly.

### Bootstrap

`scripts/bootstrap.sh [--yes]` detects apt, dnf, pacman or Homebrew and
installs the system packages. Package lists move from
`python/servo/platform/linux_packages/` and `Brewfile` to
`scripts/packages/` as plain text files (the WPT-only lists are dropped; a
pacman list is new and derived from the apt one). It then runs
`rustup toolchain install`, and installs `cargo-nextest`, `taplo-cli` and
`crown` (`cargo install --path support/crown`) when missing. As today, the
prebuilt tools come through `cargo-binstall` (1.27.0); nextest is pinned to
0.9.140 to match the `setup-ci` action, and taplo is unpinned. It checks for `python3` and says
why it is still needed. Unknown systems get a message listing what to install.
`cargo-deny` is no longer installed.

### Removed

- `mach`, `mach.bat`, `mach.ps1`, `python/` (all of it), `etc/*.py` and their
  data files (`devtools_parser_test.*`),
  `components/shared/base/generate-unicode-block.py`,
  `components/net/tests/cookie_http_state_utils.py`, `pyproject.toml`, `uv.lock`,
  `.python-version`, `servo-tidy.toml`, `servobuild.example`.
- Deleting the two generator scripts (`generate-unicode-block.py`,
  `etc/generate-full-width-mappings.py`) leaves the checked-in
  `unicode_block.rs` and `full_width.rs` with no regeneration path. Their
  header comments are updated to say so.
- mach commands with no replacement: `test-scripts`, `update-wpt`,
  `update-webgl`, `update-webgpu`, `update-hsts-preload`, `update-pub-domains`,
  `clean-nightlies`, `clean-cargo-cache`, `coverage-report`, `rustc`,
  `cargo-fix`, `fetch`, `try`.
- `.github/workflows/windows.yml` and `.github/actions/setup-python`.

### Changed

- `components/script_bindings/build.rs`: stop probing for `uv`. Use
  `$PYTHON3` if set, else `python3`, else `python` (the same variable Stylo
  reads). Error message updated.
- CI: `lint.yml` runs `scripts/lint.sh`; `linux-common.yml`, `linux.yml`,
  `macos.yml`, `upload-api-documentation.yml` and the `setup-ci` action call
  the scripts. Steps that ran `test-scripts`, coverage, or set up Python/uv
  are removed. `main.yml` currently computes its job matrix with
  `python/servo/try_parser.py`. It gets the same matrix written out by hand,
  minus Windows and coverage:
  - pull request, and push to `main`/`develop`: Linux unit tests and lint;
  - merge queue and manual dispatch: Linux and macOS arm64 unit tests, lint,
    and the MSRV build and C API jobs, on the `checked-release` profile.

  `try.yml` and `try-label.yml` are deleted; a manual dispatch of `main.yml`
  replaces them. `dispatch-workflow.yml` is simplified or removed to match.
  `book-export.yml` points at `scripts/packages/`.
- `shell.nix`: drop `uv` and the Python pin, keep `python3` for the build.
- Comments that mention mach commands (`components/net/hsts.rs`,
  `components/shared/net/pub_domains.rs`, `components/layout/sizing.rs`,
  `deny.toml`) are reworded. `deny.toml` itself stays.
- Docs: `AGENTS.md`, `CONTRIBUTING.md`, `README.md` (Windows, Android and
  OHOS build sections removed), `docs/`. `AGENTS.md` keeps the fork license
  header rule but no longer says a tool enforces it.
- `CHANGELOG.md`: "Removed" and "Changed" entries under Unreleased.

## Verification

In the worktree: `scripts/check.sh`, `scripts/lint.sh`, `scripts/test-unit.sh -p servo-url`,
and `bash -n` on every script. `shellcheck` on the scripts if it is installed.
`grep` confirms no reference to `mach`, `uv run` or `python/` remains outside
`tests/wpt/`, `third_party/`, and the bindings generator. The CI workflows
cannot be run locally; they are checked by reading.

If `scripts/lint.sh` reports existing clippy warnings or formatting
differences on `develop`, report them rather than fixing unrelated code in
this change.

## Left to the builder

- Exact argument-parsing code and help text.
- Exact pacman package names.
- How CI caching steps are adjusted once the Python steps go.
- Order of commits.

## Calls made by Claude, not the user

Platforms limited to Linux/macOS/WSL; the list of dropped commands and flags;
bootstrap's package managers; removing the Windows workflow and the try
parser; the CI matrix per trigger; deleting the two generator scripts and the
cookie test helper; bootstrap tool pins; keeping `deny.toml` and `shell.nix`; `$PYTHON3` in `build.rs`.
