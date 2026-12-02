# Move Components to `src/` Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Every crate under `components/` lives at the same relative path under `src/`, and everything that names those paths is updated.

**Architecture:** One `git mv components src`, then a scripted rewrite of the literal `components/` path prefix in a fixed list of files, plus hand edits where the path is built from separate strings. No crate is renamed and no behaviour changes.

**Tech Stack:** git, Cargo workspace, the Python `mach` tooling, GitHub Actions.

**Spec:** `docs/superpowers/specs/2026-12-02-move-components-to-src-design.md`

## Global Constraints

- Work only in the `servo-worktrees/move-components-to-src` worktree, on `feature/move-components-to-src`.
- `ffi/`, `support/`, `python/`, `tests/`, `etc/`, `third_party/`, `mach` and top-level configuration files do not move.
- Do not edit anything under `tests/wpt/` or `third_party/`.
- `Cargo.lock` must be unchanged.
- Do not rewrite `components/` inside URLs (`github.com/servo/servo/blob/...`, `mxr.mozilla.org`, `w3c.github.io/webcomponents`); they point at upstream.

## Review Focus

- A path built from separate strings (`path.join(topdir, "components", ...)`, `root_dir.join("components")`) is missed by a text search for `components/`.
- A relative path that leaves the tree and comes back (`../../components/net/tests/test.css`) breaks only when its test runs.
- `python/tidy/error_message_exceptions.txt` lists file paths; a stale entry makes tidy report "new uses of Error enum".
- The word `components` in a non-path sense (Rust toolchain `components = [...]`, "webcomponents", prose) must not be rewritten.
- `.github/CODEOWNERS` and `servo-tidy.toml` patterns silently stop matching instead of failing.

---

### Task 1: Move the directory and fix the build

**Files:**
- Move: `components/` → `src/`
- Modify: `Cargo.toml` (workspace `members`, `default-members`, every `path = "components/..."`)
- Modify: `tests/capi/build.rs:59`, and any `Cargo.toml` under `ffi/`, `support/`, `tests/` with a `components` path
- Modify: `python/servo/command_base.py:620`, `python/servo/bootstrap_commands.py:78,118`, `python/servo/testing_commands.py` (5 literal paths plus lines 385 and 436), `python/servo/devenv_commands.py`, `python/tidy/tidy.py`, `python/tidy/error_message_exceptions.txt`
- Modify: `servo-tidy.toml`, `pyproject.toml`, `etc/patch-trace-template.py`, `etc/untracked-allocations.py`, `etc/generate-full-width-mappings.py`
- Modify: `.github/CODEOWNERS`, `.github/workflows/linux.yml`

- [ ] **Step 1:** `git mv components src`.
- [ ] **Step 2:** In the files above, rewrite the path prefix `components/` to `src/`, and the separate-string forms `"components"` to `"src"`.
- [ ] **Step 3:** Inside `src/`, fix paths that are used at run or build time: `src/net/tests/fetch.rs:240` (`../../components/net/tests/test.css`) and `src/script_bindings/third_party/WebIDL/manage.py:45`. Update comments that name in-tree paths; leave URLs alone.
- [ ] **Step 4:** Verify the workspace resolves.

Run: `cargo metadata --locked --format-version 1 >/dev/null`
Expected: exit 0, and `git diff --stat -- Cargo.lock` prints nothing.

- [ ] **Step 5:** Verify the tooling.

Run: `./mach test-scripts` and `./mach test-tidy --no-progress`
Expected: test-scripts exits 0; tidy passes every step before `cargo-deny`, with no "new uses of Error enum" message.

- [ ] **Step 6:** Verify nothing is left.

Run: `git grep -n "components/" -- ':!tests/wpt' ':!third_party' ':!Cargo.lock' ':!docs/superpowers'`
Expected: only upstream URLs and "webcomponents".

- [ ] **Step 7:** Type-check one crate that uses a moved relative path.

Run: `./mach check -p servo-net`
Expected: exit 0. If the full dependency build is too slow to finish, record that and rely on CI.

### Task 2: Update the documentation

**Files:**
- Modify: `AGENTS.md` (layout table, feature steps, verification paths), `CONTRIBUTING.md`, `README.md`, `docs/media/avplayback.md`, `docs/media/webaudio.md`
- Modify: `docs/MISSING_FEATURES_BASELINE.md`: add one note at the top that its paths predate the move and that `components/` is now `src/`. Do not rewrite its 55 path references; it is a record pinned to commit `1a23561f3fd`.

- [ ] **Step 1:** Rewrite `components/` to `src/` in the files above, and reword the layout table so `src/` is described as the engine crates.
- [ ] **Step 2:** Add a line to the "Syncing with upstream" section of `CONTRIBUTING.md`: upstream still uses `components/`, so a merge follows the rename, and a crate that is new upstream arrives under `components/` and must be moved to `src/` and added to `Cargo.toml`.
- [ ] **Step 3:** Run `./mach test-tidy --no-progress`. Expected: same result as Task 1 Step 5.
