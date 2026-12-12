# Replace mach with bash scripts — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Replace `./mach` and all Python tooling with small bash scripts in `scripts/`.

**Architecture:** One executable script per command, each sourcing `scripts/lib/env.sh`, which parses the shared flags and runs cargo with the manifest path and feature set mach passes today. A `SATELLITE_DRY_RUN=1` mode prints the command instead of running it, which is what the tests assert on. After the scripts work, CI and docs move over, then the Python is deleted.

**Tech Stack:** bash, cargo, cargo-nextest, taplo, GitHub Actions.

**Spec:** `docs/superpowers/specs/2026-12-02-remove-mach-design.md`

## Global Constraints

- Work only in the worktree `/home/joseph/Projects/servo-worktrees/remove-mach` (branch `feature/remove-mach`). Never edit the main checkout.
- `./mach` still works until Task 6. Use it for nothing; verify with the new scripts.
- Every script: `#!/usr/bin/env bash`, `set -euo pipefail`, executable bit set, works from any directory.
- New files start with the fork header in `#` comments:
  ```
  # Copyright (c) 2026 Joseph Quinn
  #
  # This Source Code Form is subject to the terms of the Mozilla Public
  # License, v. 2.0. If a copy of the MPL was not distributed with this
  # file, You can obtain one at https://mozilla.org/MPL/2.0/.
  ```
  Existing upstream files keep their header unchanged.
- Commits: subject `component: Imperative summary`, `git commit -s`, ending with
  `Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>`. Do not push.
- Do not touch `tests/wpt/`, `third_party/`, `components/script_bindings/codegen/`,
  `components/script_bindings/third_party/`, `Cargo.lock`, or dependency versions.
- Platforms: Linux, macOS, WSL. No Windows, Android or OpenHarmony handling.
- Lint is exactly: rustfmt check, taplo check, clippy. Clippy always gets `-D warnings`.
- If lint finds existing warnings or formatting differences, record them for the
  final report. Do not fix unrelated code.

## Review Focus

1. Arguments with spaces (`--features "a b"`, paths) must reach cargo as one argument. Use bash arrays throughout; never build commands as strings.
2. A script run from another directory, or through a symlink-free relative path (`../scripts/check.sh`), must still find the repository root.
3. `-p <crate>` must suppress the default `--features` list, since most crates don't have those features and cargo would fail.
4. `lint.sh` must run all three checks even when the first fails, and exit non-zero if any failed.
5. `bootstrap.sh` on an unrecognised system must exit non-zero with a list of what to install, and must not call `sudo` without `--yes` or an interactive confirmation.

Each has a test in the task that owns the code (Tasks 1, 2, 3).

---

### Task 1: Shared library, cargo scripts, and the test harness

**Files:**
- Create: `scripts/lib/env.sh`, `scripts/build.sh`, `scripts/check.sh`, `scripts/clippy.sh`, `scripts/doc.sh`, `scripts/clean.sh`
- Test: `scripts/tests/run.sh`

**Interfaces:**
- Produces (in `scripts/lib/env.sh`, sourced):
  - `SATELLITE_ROOT` — absolute repository root, derived from `${BASH_SOURCE[0]}`.
  - `satellite_parse_args "$@"` — fills three global arrays and returns 0:
    `SATELLITE_PROFILE_ARGS` (empty, `(--release)`, or `(--profile NAME)`),
    `SATELLITE_FEATURE_ARGS` (empty or `(--features "space separated list")`),
    `SATELLITE_CARGO_ARGS` (everything not consumed, order kept).
    Also sets `SATELLITE_PROFILE_NAME` (`dev`, `release`, or the profile name) and `SATELLITE_HAS_PACKAGE` (0/1).
  - `satellite_setup_env` — exports the environment (below).
  - `satellite_run CMD ARGS...` — if `SATELLITE_DRY_RUN=1`, prints the command one shell-quoted line (`printf '%q '`) to stdout and returns 0; otherwise runs it and returns its exit status (it does not `exec`, because `doc.sh` and `lint.sh` continue afterwards).
  - `satellite_cargo SUBCOMMAND [EXTRA...]` — runs
    `cargo SUBCOMMAND --manifest-path "$SATELLITE_ROOT/components/servo/Cargo.toml" "${SATELLITE_PROFILE_ARGS[@]}" "${SATELLITE_FEATURE_ARGS[@]}" "${SATELLITE_CARGO_ARGS[@]}" EXTRA...` through `satellite_run`. `--manifest-path` is omitted when the caller's args already contain it.

**Flag rules for `satellite_parse_args`:**

| Flag | Effect |
|---|---|
| `--dev`, `-d` | dev profile (default) |
| `--release`, `-r` | `--release` |
| `--profile NAME`, `--profile=NAME` | `--profile NAME` |
| `--features LIST`, `--features=LIST` | appended to the feature list |
| `--no-media` | drops `media-gstreamer` |
| `--use-crown` | exports `CARGO_BUILD_RUSTC=crown`, adds feature `crown`. If `CARGO_BUILD_RUSTC` is already set to something other than `crown`: print an error to stderr, exit 1 |
| `-p X`, `--package X`, `--package=X` | passed through; sets `SATELLITE_HAS_PACKAGE=1` |
| `--` | everything after goes to `SATELLITE_CARGO_ARGS` unparsed, including the `--` |
| anything else | passed through |

Default features, in this order: `background_hang_monitor bluetooth default_web_features gamepad testbinding media-gstreamer`. When `SATELLITE_HAS_PACKAGE=1`, `SATELLITE_FEATURE_ARGS` is empty unless the user gave `--features` or `--use-crown`, in which case it holds only those.

**`satellite_setup_env`:** appends `suppressions=$SATELLITE_ROOT/support/suppressed_leaks_for_asan.txt` to `LSAN_OPTIONS` (colon separated). On macOS, if `/Library/Frameworks/GStreamer.framework/Versions/1.0` exists, prepend its `bin` to `PATH` and its `lib` to `DYLD_FALLBACK_LIBRARY_PATH`.

**Scripts:**

| Script | Command |
|---|---|
| `build.sh` | prints `Building <profile> build with crown enabled|disabled.` to stderr, then `satellite_cargo build --timings` |
| `check.sh` | `satellite_cargo check` |
| `clippy.sh` | `satellite_cargo clippy -- --deny=clippy::disallowed_types --warn=clippy::redundant-clone -D warnings`. If the user's args contain `--`, their trailing args are kept and these three are appended after them |
| `doc.sh` | `RUSTC=rustc satellite_cargo doc --lib --keep-going`, then copy `etc/doc.servo.org/*` into `${CARGO_TARGET_DIR:-$SATELLITE_ROOT/target}/doc/` (skipped in dry-run) |
| `clean.sh` | `cargo clean --manifest-path "$SATELLITE_ROOT/Cargo.toml" "$@"` through `satellite_run` |

Every script accepts `-h`/`--help` and prints a usage block listing its flags.

- [ ] **Step 1: Write the test harness and failing tests**

`scripts/tests/run.sh`: plain bash, no framework. Helper `expect_contains NAME "$output" "substring"` and `expect_not_contains`, a failure counter, exit 1 if any failed, final line `N passed, M failed`. All tests run scripts with `SATELLITE_DRY_RUN=1` and `env -u CARGO_BUILD_RUSTC`. `F` below is the default feature string.

```
check.sh                       → contains "cargo check --manifest-path", "components/servo/Cargo.toml", "--features background_hang_monitor\ bluetooth\ default_web_features\ gamepad\ testbinding\ media-gstreamer"
check.sh --no-media            → not contains "media-gstreamer"
check.sh --features "a b"      → contains "testbinding\ media-gstreamer\ a\ b"
check.sh -p servo-url          → contains "-p servo-url"; not contains "--features"
check.sh -p servo-url --features x → contains "--features x"; not contains "bluetooth"
build.sh                       → contains "cargo build", "--timings"; not contains "--release"
build.sh -r                    → contains "--release"
build.sh --profile production  → contains "--profile production"
build.sh --use-crown           → contains "media-gstreamer\ crown"
CARGO_BUILD_RUSTC=other build.sh --use-crown → exit status 1, stderr contains "CARGO_BUILD_RUSTC"
build.sh --locked -j 4         → contains "--locked -j 4"
clippy.sh                      → output ends with "-- --deny=clippy::disallowed_types --warn=clippy::redundant-clone -D warnings"
clippy.sh -- -A clippy::foo    → contains "-- -A clippy::foo --deny=clippy::disallowed_types"; exactly one " -- "
doc.sh                         → contains "cargo doc", "--lib", "--keep-going"
clean.sh                       → contains "cargo clean --manifest-path"; not contains "components/servo"
(cd /tmp && "$ROOT/scripts/check.sh") → contains "$ROOT/components/servo/Cargo.toml"
check.sh --help                → exit 0, contains "Usage"
```

- [ ] **Step 2: Run to verify it fails**

Run: `bash scripts/tests/run.sh`
Expected: failures, "No such file" for each script.

- [ ] **Step 3: Implement `scripts/lib/env.sh` and the five scripts** as specified above.

- [ ] **Step 4: Run tests**

Run: `bash scripts/tests/run.sh && for f in scripts/*.sh scripts/lib/*.sh scripts/tests/*.sh; do bash -n "$f"; done; command -v shellcheck && shellcheck -x scripts/*.sh scripts/lib/*.sh`
Expected: `17 passed, 0 failed` (or more), no syntax errors, shellcheck clean if installed.

- [ ] **Step 5: Real run**

Run: `scripts/check.sh -p servo-url`
Expected: cargo finishes with exit 0. (A first run in this worktree compiles dependencies and can take several minutes.)

- [ ] **Step 6: Commit**

```bash
git add scripts && git commit -s -m "build: Add bash scripts for cargo build, check, clippy, doc and clean"
```

---

### Task 2: fmt, lint and test-unit scripts

**Files:**
- Create: `scripts/fmt.sh`, `scripts/lint.sh`, `scripts/test-unit.sh`, `scripts/lib/packages.sh`
- Modify: `scripts/tests/run.sh`

**Interfaces:**
- Consumes: `SATELLITE_ROOT`, `satellite_parse_args`, `satellite_setup_env`, `satellite_run`, the `SATELLITE_*` arrays from Task 1.
- Produces: `scripts/lib/packages.sh` defines array `SATELLITE_SELF_CONTAINED_TESTS` (the 28 names in `python/servo/testing_commands.py`, `self_contained_tests`, copied in order) — read by `test-unit.sh` only.

**fmt and lint:**

Both use these arrays, defined once in `scripts/lib/env.sh`:

```bash
SATELLITE_RUSTFMT_ARGS=(--config unstable_features=true --config binop_separator=Back
                   --config imports_granularity=Module --config group_imports=StdExternalCrate)
SATELLITE_TOML_GLOBS=('*.toml' '.cargo/*.toml' 'components/*/*.toml' 'components/*/*/*.toml'
                 'components/media/backends/*/*.toml' 'components/media/*/*/*/*.toml'
                 'support/*/*.toml' 'tests/unit/*/*.toml')
```

The globs are passed to taplo quoted (taplo expands them), with `RUST_LOG=error`, from `SATELLITE_ROOT`.

| Script | Behaviour |
|---|---|
| `fmt.sh` | `cargo fmt --all -- "${SATELLITE_RUSTFMT_ARGS[@]}"`, then `taplo fmt "${SATELLITE_TOML_GLOBS[@]}"` |
| `lint.sh` | Three steps, each announced on stderr as `==> rustfmt`, `==> taplo`, `==> clippy`: `cargo fmt --all -- "${SATELLITE_RUSTFMT_ARGS[@]}" --check`; `taplo fmt --check "${SATELLITE_TOML_GLOBS[@]}"`; `scripts/clippy.sh "$@"`. All three always run. Ends with a one-line summary per step (`ok`/`FAILED`) and exits 1 if any failed. If `taplo` is not on `PATH`, that step fails with `taplo not found. Run scripts/bootstrap.sh`. |

**test-unit:**

- Flags handled before `satellite_parse_args`: `--doc`, `--nextest-profile NAME`, `--nocapture`, `--bench`.
- Package list when no `-p` given: every directory name `D` in `tests/unit/` as `-p D_tests`, plus `-p NAME` for each of `SATELLITE_SELF_CONTAINED_TESTS`. With `-p X`: if `X` is in `SATELLITE_SELF_CONTAINED_TESTS` use `-p X`, else `-p X_tests`.
- Default: `cargo nextest run`. Non-dev/release profiles are passed as `--cargo-profile NAME` (nextest's name for it); `--nextest-profile NAME` becomes `--profile NAME`. `--doc`: `cargo test --doc` with `--profile NAME`. `--bench`: `cargo bench`.
- Appends `--no-fail-fast` unless `--no-run` was given.
- No `--manifest-path` and no default `--features` (it always passes `-p`), so it calls `satellite_run cargo ...` directly, from `SATELLITE_ROOT`.

- [ ] **Step 1: Add failing tests to `scripts/tests/run.sh`**

```
fmt.sh                          → contains "cargo fmt --all -- --config unstable_features=true", "taplo fmt"; not contains "--check"
lint.sh                         → contains "--check" twice (rustfmt and taplo lines), "cargo clippy", "-D warnings"
test-unit.sh -p servo-url       → contains "cargo nextest run", "-p servo-url", "--no-fail-fast"; not contains "servo-url_tests", "--features"
test-unit.sh -p script          → contains "-p script_tests"
test-unit.sh                    → contains "-p satellite", "-p servo-net", and "-p X_tests" for one real directory X of tests/unit
test-unit.sh --doc -p servo-url → contains "cargo test --doc"; not contains "nextest"
test-unit.sh --profile checked-release --nextest-profile ci → contains "--cargo-profile checked-release", "--profile ci"
test-unit.sh --no-run           → not contains "--no-fail-fast"
```

And one non-dry-run test for Review Focus 4: put a fake `cargo` and `taplo` first on `PATH` (in a `mktemp -d` dir) where `cargo fmt` exits 1 and everything else exits 0 and each appends its args to a log file. Run `lint.sh`. Assert: exit status 1; the log shows `fmt`, the taplo call, and `clippy` all ran.

- [ ] **Step 2: Run to verify the new tests fail**

Run: `bash scripts/tests/run.sh` — Expected: the new tests fail with "No such file".

- [ ] **Step 3: Implement the three scripts and `packages.sh`.**

- [ ] **Step 4: Run tests**

Run: `bash scripts/tests/run.sh` — Expected: `0 failed`.

- [ ] **Step 5: Real runs, record results**

Run: `scripts/test-unit.sh -p servo-url` — Expected: tests pass.
Run: `scripts/lint.sh 2>&1 | tee /tmp/claude-1000/-home-joseph-Projects-satellite/7d22302e-8bd3-4acc-8dbb-c511505c9e57/scratchpad/lint-baseline.txt`
Expected: it completes and prints the three-line summary. Failures here are existing problems on `develop`; keep the file for the final report and do not fix them. (Clippy over the whole crate is a long build.)

- [ ] **Step 6: Commit**

```bash
git add scripts && git commit -s -m "build: Add bash scripts for fmt, lint and unit tests"
```

---

### Task 3: Bootstrap script and package lists

**Files:**
- Create: `scripts/bootstrap.sh`, `scripts/packages/apt.txt`, `scripts/packages/dnf.txt`, `scripts/packages/xbps.txt`, `scripts/packages/pacman.txt`, `scripts/packages/Brewfile`, `scripts/packages/README.md`
- Modify: `scripts/tests/run.sh`

**Interfaces:**
- Consumes: `SATELLITE_ROOT`, `satellite_run` from Task 1.

**Package lists:** one package per line, `#` comments allowed.
- `apt.txt`: contents of `python/servo/platform/linux_packages/apt/apt_common.txt` followed by `apt_ubuntu_only.txt`, plus `python3`. Not `apt_wpt.txt`.
- `dnf.txt`: `dnf/dnf_base.txt` plus `python3`. `xbps.txt`: `xbps/xbps_base.txt` plus `python3`.
- `Brewfile`: copy of `python/servo/platform/Brewfile`.
- `pacman.txt`: new; Arch equivalents of `apt.txt` (`base-devel`, `clang`, `cmake`, `curl`, `git`, `gperf`, `python`, `dbus`, `freetype2`, `mesa`, `glib2`, `gstreamer`, `gst-plugins-base`, `gst-plugins-good`, `gst-plugins-bad`, `gst-plugins-ugly`, `gst-libav`, `gst-rtsp-server`, `gst-editing-services`, `harfbuzz`, `xz`, `systemd-libs`, `libunwind`, `vulkan-icd-loader`, `libx11`, `libxcb`, `libxmu`, `llvm`, `m4`, `libxkbcommon`, `libxkbcommon-x11`). Mark the file as untested against a clean Arch install.
- `README.md`: what the files are, and that the old `generate_pkg_list.sh` is gone.

**`bootstrap.sh [--yes] [--skip-platform] [--skip-lints] [--skip-nextest]`:**

1. Platform packages (unless `--skip-platform`). Detection order: `brew` if `uname` is Darwin; else first found of `apt-get`, `dnf`, `pacman`, `xbps-install`. Commands:
   - apt: `sudo apt-get install -y --no-install-recommends` with packages filtered to those `apt-cache show` knows (mach does the same, so Debian skips Ubuntu-only names)
   - dnf: `sudo dnf install -y`; pacman: `sudo pacman -S --needed --noconfirm`; xbps: `sudo xbps-install -y`
   - brew: `brew bundle install --file scripts/packages/Brewfile`
   - Without `--yes`: print the command and ask `Proceed? [y/N]`; if stdin is not a terminal, exit 1 telling the user to pass `--yes`.
   - None found: print `Unsupported system. Install these yourself:` and the apt list to stderr, exit 1.
   - NixOS (`/etc/NIXOS` exists): print `Use nix-shell (shell.nix).` and skip this step.
2. `rustup show active-toolchain || rustup toolchain install` (run in `SATELLITE_ROOT`; warn and continue if `rustup` is missing).
3. `cargo-binstall` if missing: `cargo install --locked cargo-binstall@1.27.0`.
4. Unless `--skip-nextest`: `cargo-nextest` if missing: `cargo binstall --no-confirm cargo-nextest@0.9.140`.
5. Unless `--skip-lints`: `taplo` if missing: `cargo binstall --no-confirm taplo-cli`; `crown` always: `cargo install --path "$SATELLITE_ROOT/support/crown" --force` (same as mach's `install_crown`; check `python/servo/platform/base.py` for the exact flags and copy them).
6. Check `python3`: if missing, exit 1 with `python3 is required at build time by the WebIDL bindings generator and Stylo.`

All commands go through `satellite_run`, so dry-run works.

- [ ] **Step 1: Add failing tests**

Using a temp `PATH` directory containing only fake executables (so detection is controlled), with `SATELLITE_DRY_RUN=1`:

```
fake apt-get + apt-cache (apt-cache show exits 0), --yes → contains "sudo apt-get install -y --no-install-recommends", "build-essential"
fake pacman only, --yes                                  → contains "sudo pacman -S --needed --noconfirm"
no package manager on PATH, --yes                        → exit 1, stderr contains "Unsupported system"
fake apt-get, no --yes, stdin </dev/null                 → exit 1, stderr contains "--yes"; stdout not contains "sudo"
--yes --skip-platform --skip-lints --skip-nextest        → not contains "sudo", "taplo", "nextest"
--yes --skip-platform                                    → contains "cargo-nextest@0.9.140", "taplo-cli", "support/crown"
```

(The temp `PATH` needs real `bash`, `uname`, `grep`, `sed`, `cat` symlinked in, and for the last two a fake `cargo` and `python3`.)

- [ ] **Step 2: Run to verify they fail** — `bash scripts/tests/run.sh`, new tests fail.
- [ ] **Step 3: Implement `bootstrap.sh` and the package files.**
- [ ] **Step 4: Run tests** — `bash scripts/tests/run.sh` → `0 failed`; `bash -n scripts/bootstrap.sh`.
- [ ] **Step 5: Real dry run on this machine** — `SATELLITE_DRY_RUN=1 scripts/bootstrap.sh --yes` prints a plausible command list for this system.
- [ ] **Step 6: Commit**

```bash
git add scripts && git commit -s -m "build: Add bootstrap script and package lists"
```

---

### Task 4: Bindings build script without uv

**Files:**
- Modify: `components/script_bindings/build.rs:82-146` (`try_python_command`, `find_python`)

- [ ] **Step 1: Rewrite `find_python() -> Command`**

Order: the `PYTHON3` environment variable if set and non-empty (used as the program, no fallback if it fails `--version`: panic naming the variable); else `python3`; else `python`. Remove the `uv` probe and its warnings. Add `println!("cargo::rerun-if-env-changed=PYTHON3");` next to the other `rerun-if` lines. Panic message when nothing works: ``No suitable python found! Tried: `python3`, `python`. Install Python 3.11 or newer, or set PYTHON3.`` Update the doc comments. `try_python_command` keeps its signature.

- [ ] **Step 2: Verify**

Run: `scripts/check.sh -p servo-script-bindings`
Expected: exit 0, and no `uv` warning in the output.
Run: `PYTHON3=/nonexistent scripts/check.sh -p servo-script-bindings; echo $?`
Expected: build script panics mentioning `PYTHON3`; non-zero.

- [ ] **Step 3: Commit**

```bash
git commit -s -am "script_bindings: Find Python without uv"
```

---

### Task 5: Move CI to the scripts

**Files:**
- Modify: `.github/workflows/main.yml`, `lint.yml`, `linux-common.yml`, `linux.yml`, `linux-arm64.yml` (if it calls mach or Python), `macos.yml`, `upload-api-documentation.yml`, `book-export.yml`, `dispatch-workflow.yml`, `.github/actions/setup-ci/action.yml`
- Delete: `.github/workflows/windows.yml`, `try.yml`, `try-label.yml`, `.github/actions/setup-python/`

Read each workflow fully before editing. Substitutions:

| Old | New |
|---|---|
| `./mach build --use-crown --locked --profile P ARGS` | `scripts/build.sh --use-crown --locked --profile P ARGS` |
| `./mach test-unit --profile P --nextest-profile ci` | `scripts/test-unit.sh --profile P --nextest-profile ci` |
| `./mach test-unit --profile P --doc` | `scripts/test-unit.sh --profile P --doc` |
| `./mach clippy --locked --github-annotations -- -- --deny warnings` and `./mach test-tidy ...` | one step: `scripts/lint.sh --locked` |
| `./mach doc` | `scripts/doc.sh` |
| `./mach bootstrap --yes --skip-nextest [--skip-lints]` | `scripts/bootstrap.sh --yes --skip-nextest [--skip-lints]` |
| `./mach test-scripts` steps | `bash scripts/tests/run.sh` |
| steps using `setup-python`, `uv`, `.python-version` | removed |
| coverage job and steps (`--code-coverage`, `cargo-llvm-cov`, `coverage` inputs) | removed |

`main.yml`: delete the `decision` job. `build` gets a static matrix chosen with `if:` on jobs or two matrix job definitions, giving:
- `pull_request` and `push`: `{workflow: linux, profile: release, unit_tests: true}` and `{workflow: lint}`. Take the exact values (profile, `build_libservo`, `capi`, `build_args`) from what `python ./python/servo/try_parser.py linux-unit-tests lint` prints; run that once with `uv run` before the Python is deleted in Task 6 and copy the JSON.
- `merge_group` and `workflow_dispatch`: the entries from `python ./python/servo/try_parser.py fail-fast full`, minus every Windows entry and any coverage flag. Keep macOS arm64, the MSRV build (`build_libservo`) and `capi` entries as printed.
`dispatch-workflow.yml`: remove the `windows` branch and the `coverage` input. `lint.yml`: `fetch-depth` no longer needs full history; set it to 1.
`book-export.yml`: paths `python/servo/platform/linux_packages` → `scripts/packages`; if it runs `generate_pkg_list.sh`, delete the workflow instead and say so in the commit message.

- [ ] **Step 1: Capture the two matrices** with `uv run --frozen python python/servo/try_parser.py ...` and save the output in the scratchpad.
- [ ] **Step 2: Edit the workflows** as above.
- [ ] **Step 3: Verify**

Run: `grep -rnE "mach|python|uv |try_parser|windows|coverage" .github/`
Expected: no hits except `python3` package names or unrelated words (e.g. action names); review each remaining hit.
Run: `for f in .github/workflows/*.yml .github/actions/*/action.yml; do ruby -ryaml -e 'YAML.load_file(ARGV[0])' "$f" || echo "BAD $f"; done` (or `yq`, whichever is installed; if neither, `actionlint` or skip and say so).
Expected: no `BAD` lines. Every `uses: ./.github/...` path still exists.

- [ ] **Step 4: Commit**

```bash
git add -A .github && git commit -s -m "ci: Run the bash scripts instead of mach"
```

---

### Task 6: Delete mach and the Python

**Files:**
- Delete: `mach`, `mach.bat`, `mach.ps1`, `python/`, `pyproject.toml`, `uv.lock`, `.python-version`, `servo-tidy.toml`, `servobuild.example`, every `etc/*.py`, `etc/devtools_parser_test.json`, `etc/devtools_parser_test.pcap`, `components/shared/base/generate-unicode-block.py`, `components/net/tests/cookie_http_state_utils.py`
- Modify: `shell.nix`, `.gitignore`, `.gitattributes`, `.vscode/` settings (remove Python/venv/mach entries where present), `deny.toml:14-15`, `components/net/hsts.rs:90`, `components/shared/net/pub_domains.rs:9-14`, `components/layout/sizing.rs:285`, the header comments of `components/shared/base/unicode_block.rs` and `components/layout/flow/inline/full_width.rs`, `scripts/lib/env.sh` (drop nothing; confirm no `python/` glob)

Details:
- `shell.nix`: remove `uv`, the `python311` pin comment and anything that exists only for mach or Android (`buildAndroid`); keep a `python3` in the package list. Update the first-line comment.
- Comments: say what is true now. `hsts.rs` and `pub_domains.rs`: the lists are checked in and there is no update command in this fork. `sizing.rs:285`: read the surrounding code; if the comment exists only to satisfy tidy, delete the comment and keep the code compiling and rustfmt-clean. The two generated `.rs` files: replace "generated by <script>" with a note that the generator was removed and the file is now maintained by hand. `deny.toml`: drop the two mach lines, keep the setting.
- Before deleting `etc/*.py`, `grep -rn` each filename across the repo (excluding `tests/wpt`, `third_party`) and fix or remove any reference.

- [ ] **Step 1: Delete and edit** as listed (`git rm -r`).
- [ ] **Step 2: Verify nothing is left**

Run:
```bash
git ls-files '*.py' | grep -v -e '^tests/wpt/' -e '^third_party/' -e '^components/script_bindings/'
grep -rInE '\bmach\b|uv run|\.python-version|servo-tidy|servobuild|test-tidy' . \
  --exclude-dir=.git --exclude-dir=target --exclude-dir=tests --exclude-dir=third_party \
  --exclude-dir=superpowers --exclude=Cargo.lock --exclude=CHANGELOG.md \
  | grep -vE 'AGENTS.md|CONTRIBUTING.md|README.md|^./docs/'
```
Expected: both print nothing (docs are Task 7).

- [ ] **Step 3: Verify the build still works**

Run: `bash scripts/tests/run.sh && scripts/check.sh && scripts/test-unit.sh -p servo-url && scripts/test-unit.sh -p servo-net --no-run`
Expected: all exit 0 (`servo-net` proves the cookie test helper wasn't needed at compile time; if its tests reference the deleted file at runtime, find the reference and remove it).

- [ ] **Step 4: Commit**

```bash
git add -A && git commit -s -m "build: Remove mach and the Python tooling"
```

---

### Task 7: Documentation and changelog

**Files:**
- Modify: `AGENTS.md`, `CONTRIBUTING.md`, `README.md`, `docs/HACKING_QUICKSTART.md`, any other `docs/*.md` that mentions mach, `CHANGELOG.md`, `PULL_REQUEST_TEMPLATE.md` (if it mentions mach)

Content decisions:
- Command mapping everywhere: `./mach bootstrap|build|check|clippy|fmt|test-unit|doc` → `scripts/<name>.sh`; `./mach test-tidy` → `scripts/lint.sh`; `./mach test-scripts` → `bash scripts/tests/run.sh`.
- `AGENTS.md`: layout table row `python/` is replaced by `scripts/` ("build, lint and test scripts; `lib/env.sh` holds the shared cargo setup"). "Always use `./mach`" becomes "Use the scripts in `scripts/` rather than calling `cargo` directly; they pass the manifest path and the feature set." Lint description: "`scripts/lint.sh` runs rustfmt, taplo and clippy with `-D warnings`". Keep the license-header rule, and state that no tool checks it. Add one line: the build still needs `python3` on `PATH` for the WebIDL bindings generator and Stylo. Remove the line about `./mach test-scripts`.
- `CONTRIBUTING.md`: same mapping; line 201 loses "`./mach test-tidy` accepts this header".
- `README.md`: Linux and macOS sections use the scripts; delete the Windows, Android and OpenHarmony build sections; prerequisites list `python3` instead of `uv`.
- `CHANGELOG.md` under Unreleased:
  - **Removed:** `./mach` and all Python build tooling (`python/`, `uv`, `pyproject.toml`); the tidy linter's license, WebIDL, lockfile and `cargo deny` checks; Windows CI and Windows/Android/OpenHarmony build instructions; the `try` workflows; mach commands `update-wpt`, `update-webgl`, `update-webgpu`, `update-hsts-preload`, `update-pub-domains`, `clean-nightlies`, `clean-cargo-cache`, `coverage-report`, `rustc`, `cargo-fix`, `fetch`; sanitizer and coverage build modes; the `.servobuild` config file.
  - **Changed:** builds, checks, lint and tests run through `scripts/*.sh`; lint is rustfmt, taplo and clippy with `-D warnings`; `script_bindings` finds Python through `PYTHON3`, `python3`, then `python`, and no longer uses `uv`.
  - Leave existing entries that mention `./mach` as they are (they describe past changes) unless they sit under Unreleased and are now false; reword those.

- [ ] **Step 1: Edit the docs.**
- [ ] **Step 2: Verify**

Run: `grep -rnE '\bmach\b|\buv\b' AGENTS.md CONTRIBUTING.md README.md docs --exclude-dir=superpowers PULL_REQUEST_TEMPLATE.md`
Expected: no hits (a Servo Book URL containing `#mach` should be replaced by the plain book URL).
Run: every `scripts/...` path named in the docs exists: `grep -rhoE 'scripts/[a-z-]+\.sh' AGENTS.md CONTRIBUTING.md README.md docs | sort -u | xargs ls`
Expected: no "No such file".

- [ ] **Step 3: Commit**

```bash
git add -A && git commit -s -m "docs: Describe the bash scripts instead of mach"
```

---

### Task 8: Final verification

- [ ] **Step 1:** `bash scripts/tests/run.sh` → `0 failed`.
- [ ] **Step 2:** `scripts/check.sh` → exit 0.
- [ ] **Step 3:** `scripts/lint.sh` → compare with the Task 2 baseline. Anything new was introduced by this branch and must be fixed; anything already in the baseline is reported, not fixed.
- [ ] **Step 4:** `scripts/test-unit.sh -p servo-url` → pass.
- [ ] **Step 5:** `git status --short` is empty; `git log --oneline develop..HEAD` shows the commits above.
- [ ] **Step 6:** Report: what was verified with output, the lint baseline findings, and what could not be verified locally (CI workflows, macOS, bootstrap on dnf/pacman/xbps/brew).
