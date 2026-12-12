# Single `satellite` Crate Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Fold every engine library crate into the `satellite` package as flat, `servo`-free modules, merge the six proc-macro crates into `satellite-macros`, and rename the C API to `satellite_capi`, with the tree building and tests passing after every stage.

**Architecture:** A throwaway rewrite tool (in the session scratchpad, not committed) moves one crate at a time: it mounts the crate's existing `lib.rs` as a `#[path]` module of `src/servo/lib.rs`, rewrites `crate::`/`$crate::` inside it, rewrites the crate's extern name to `crate::<module>::` across `satellite`, and folds its `Cargo.toml` (dependencies, features, target tables) into `src/servo/Cargo.toml`. Stages run top-down through the dependency graph so nothing outside `satellite` ever depends on something inside it. Directories under `src/` do not move.

**Tech Stack:** Rust 2024, Cargo workspaces, bash + PowerShell scripts in `scripts/`, Python 3 (throwaway tool only, run with `-I`).

**Spec:** `docs/superpowers/specs/2026-12-03-single-satellite-crate-design.md`

## Global Constraints

- No workspace package or library name contains `servo` when done (proc-macro package is `satellite-macros`; C API is `satellite-capi` / `satellite_capi` / header dir `satellite/`).
- Module name = current extern key minus `servo_` prefix; `media` (pkg `servo-media-thread`) → `media_thread`; `fonts`/`servo_fonts` → `fonts`. Inside `src/servo/lib.rs` external crates `url` and `tracing` are written `::url` / `::tracing`.
- Each former crate is mounted as `#[doc(hidden)] pub mod <name>;` (plus the `cfg` that gated its dependency).
- Former crate-level `#![deny(..)]`/`#![expect(..)]`/`#![allow(..)]` stay as module inner attributes; `#![feature]`, `#![register_tool]`, `#![recursion_limit]`, `#![crate_name]`, `#![doc(html_*)]` move to (or are dropped in favour of) the `satellite` root. No new blanket `allow` at the `satellite` root.
- Every existing `satellite` feature keeps its name and effect.
- Rust types (`Servo`, `ServoUrl`, …), `src/` directory names, external deps, and `third_party/spacey` are untouched.
- New files use the fork MPL header with `Copyright (c) 2026 Joseph Quinn`; moved upstream files keep their headers.
- Commits: `component: Short imperative summary`, `git commit -s`, ending with `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`. Work only in `../servo-worktrees/single-satellite-crate`.
- Don't change dependency versions; `Cargo.lock` changes only by package removal/rename.

## Review Focus

1. **Root glob shadowing.** `pub use embedder_traits::*` at the `satellite` root: a new root module with the same name as a glob-imported item silently wins. Expect every name embedders import today to resolve to the same item. → Task 7 adds an API-surface diff test.
2. **Non-default feature sets.** `--no-default-features`, and each optional feature alone (`bluetooth`, `webgpu`, `webxr`, `media-gstreamer`, `baked-in-resources`, `harfbuzz`), must still compile; a module gated wrong only shows up there. → Every stage's verification runs the feature matrix in Task 1's `check-matrix.sh`.
3. **Platform modules not built on Linux** (macOS fonts, Android/OHOS media render, Windows allocator). Expect them gated by `target_os` exactly as their dependency was. → Task 8 pushes the branch and requires macOS CI green; Task 1's matrix adds `cargo check --target x86_64-apple-darwin -p satellite` when that target is installed.
4. **Merged build scripts' generated files.** Two former crates writing the same `OUT_DIR` filename (e.g. `ConcreteInheritTypes.rs` in both `script` and `script_webgpu`) would silently overwrite each other. → Task 4 puts each crate's output under `OUT_DIR/<module>/` and its test asserts both files exist and differ.
5. **`CARGO_MANIFEST_DIR` in moved code** (`src/fonts/tests/*.rs`, `src/pixels/benches/load_from_memory.rs`) now resolves to `src/servo`. → Task 5 rewrites them and runs those tests.

---

### Task 1: Rewrite tool and stage-check script

**Files:**
- Create (scratchpad, not committed): `/tmp/claude-1000/s/845230288165/scratchpad/merge/mapping.tsv`, `merge_crate.py`, `test_merge_crate.py`, `fixture/` (a 3-crate mini workspace), `check-matrix.sh`

**Interfaces:**
- Produces: `python3 -I merge_crate.py --repo <worktree> <package-name>`; exit 0 on success, prints the files it touched. `bash check-matrix.sh <worktree>` runs the verification matrix and exits non-zero on the first failure.
- `mapping.tsv` columns: `package  extern_keys(comma)  module  lib_rs_path  cfg_gate(or -)`; one row per library package in the spec's table, generated from `cargo metadata --no-deps` and hand-corrected for the two exceptions.

- [ ] **Step 1: Write fixture + failing tests** (`test_merge_crate.py`, run with `python3 -I -m pytest` or plain `unittest`):
  - `test_mounts_module`: after merging `leaf-servo-x` (lib `servo_x`) into fixture `top`, `top/lib.rs` contains `#[doc(hidden)]\n#[path = "../x/lib.rs"]\npub mod x;`.
  - `test_rewrites_crate_paths`: in moved files `crate::a::b` → `crate::x::a::b`, `$crate::m!` → `$crate::x::m!`, `pub(in crate::a)` → `pub(in crate::x::a)`; `pub(crate)` unchanged.
  - `test_rewrites_extern_paths`: in `top`, `use servo_x::{A, b::C};` → `use crate::x::{A, b::C};`, `servo_x::f()` → `crate::x::f()`, `#[servo_x::attr]` → `#[crate::x::attr]`; `foo.servo_x::` not touched; `other_servo_x::` not touched; `extern crate servo_x;` deleted.
  - `test_folds_cargo`: `top/Cargo.toml` gains `x`'s deps (union of features, `optional` kept, `[target.'cfg(..)'.dependencies]` kept), loses the `servo-x` dependency, and `x`'s `[features] f = ["dep:y"]` appears as `f = ["dep:y"]`; a name clash with an existing different `top` feature becomes `x-f` and `feature = "f"` in `x`'s files becomes `feature = "x-f"`; an existing `top` feature `g = ["servo-x/g"]` becomes `g = ["g-of-x-expansion…"]` (the moved feature's own list).
  - `test_root_attrs`: `#![feature(..)]`/`#![register_tool(..)]` lines are removed from the moved `lib.rs` and reported on stdout for hand placement; `#![deny(unsafe_code)]` stays.
- [ ] **Step 2: Run; expect all FAIL** (`merge_crate.py` missing).
- [ ] **Step 3: Implement `merge_crate.py`.** Path rewrites are regex over `.rs` files with the left boundary `(?<![\w$.:])` and right `::`; skip string literals only when trivially detectable (lines inside `r#"…"#` are rare — report and leave them). Cargo folding uses `tomllib` to read and emits text edits (the tool may rewrite the whole `[dependencies]` tables of `src/servo/Cargo.toml`; `scripts/fmt.sh` runs taplo afterwards). Remove the merged package's `Cargo.toml` and its entry in root `[workspace.dependencies]`; leave its `src/` directory and sources in place.
- [ ] **Step 4: Run tests; expect PASS.**
- [ ] **Step 5: Write `check-matrix.sh`**: `scripts/check.sh`; `scripts/check.sh --no-default-features`; `scripts/check.sh --features bluetooth,webgpu,webxr,harfbuzz,media-gstreamer`; `scripts/check.sh --tests`; then `cargo check --target x86_64-apple-darwin -p satellite` only if `rustup target list --installed` includes it. Run it once on the unmodified worktree and record the baseline (anything already failing is noted, not fixed).
- [ ] **Step 6: Commit** the spec and plan only: `docs: Design and plan for a single satellite crate`.

### Task 2: Stage A — top of the graph

Merge, in order: `servo-layout`, `servo-script`, `servo-constellation`, then `servo-script-webgpu`, `servo-script-webcrypto`, `servo-metrics`, `servo-layout-api`.

**Interfaces:**
- Consumes: Task 1 tool and `check-matrix.sh`.
- Produces: `satellite::{layout, script, constellation, script_webgpu, script_webcrypto, metrics, layout_api}`. `tests/unit/script` (`script_tests`) depends on `satellite` and uses `satellite::script::…`.

- [ ] **Step 1:** Run the tool for each package; place the reported root attributes in `src/servo/lib.rs` (`#![cfg_attr(crown, feature(register_tool))]`, `#![cfg_attr(crown, register_tool(crown))]` once).
- [ ] **Step 2:** Merge the build scripts of `script`, `script_webgpu`, `script_webcrypto` into `src/servo/build.rs` (create; fork header). Defer the `OUT_DIR` sub-directory split to Task 4 only if `check-matrix.sh` already passes; otherwise do it here.
- [ ] **Step 3:** Move `[profile.dev.package.servo-script] codegen-units = 16` (and its comment) to `[profile.dev.package.satellite]`.
- [ ] **Step 4:** `bash check-matrix.sh <worktree>` → all PASS; `scripts/test-unit.sh -p script_tests` → PASS.
- [ ] **Step 5: Commit** `satellite: Merge layout, script and constellation into the satellite crate`.

### Task 3: Stages B–D — middle of the graph

Same procedure as Task 2, one commit per stage, `check-matrix.sh` green before each commit:

- **B** (levels 9–8): `servo-script-traits`, `servo-script-bindings`, `servo-paint`, `servo-devtools`, `servo-net`, `servo-constellation-traits`, `servo-canvas`. Fold `script_bindings`' and `devtools`' build scripts into `src/servo/build.rs`.
- **C** (levels 7–6): `servo-webgl`, `servo-storage`, `servo-media-auto`, `servo-fonts`, `servo-devtools-traits`, `servo-webxr`, `servo-webgpu`, `servo-net-traits`, `servo-media-thread`, `servo-media-ohos`, `servo-media-gstreamer`, `servo-media-dummy`, `servo-canvas-traits`, `servo-bluetooth`. Fold `media/backends/ohos/build.rs` under `#[cfg(target_env = "ohos")]`-equivalent `CARGO_CFG_*` checks.
- **D** (level 5): `servo-webxr-api`, `servo-webdriver-server`, `servo-wakelock`, `servo-paint-api`, `servo-media-gstreamer-render-unix`, `servo-media-gstreamer-render-android`, `servo-media`, `servo-default-resources`, `servo-bluetooth-traits`. `servo-media-examples` → package `satellite-media-examples`, depending on `satellite`.

Commit subjects: `satellite: Merge <short list> into the satellite crate`.

### Task 4: Stages E–G — bottom of the graph, build-script layout

- **E** (levels 4–3): `servo-webgpu-traits`, `servo-storage-traits`, `servo-profile`, `servo-media-gstreamer-render`, `servo-media-audio`, `servo-fonts-traits`, `servo-embedder-traits` (+ its `build.rs`), `servo-background-hang-monitor`, `servo-profile-traits`, `servo-pixels`, `servo-media-webrtc`, `servo-media-player`, `servo-background-hang-monitor-api`.
- **F** (levels 2–1): `servo-xpath`, `servo-url`, `servo-timers`, `servo-media-traits`, `servo-media-streams`, `servo-geometry`, `servo-base`, `servo-malloc-size-of`, `servo-config`.
- **G** (level 0 libraries): `servo-webvtt`, `servo-svg`, `servo-hyper-serde`, `servo-allocator` (+ `build.rs`).
- `tests/unit/{profile,malloc_size_of}` depend on `satellite` and use `satellite::<module>::…`.

- [ ] **Step 1: Failing test for generated-file separation.** Add `#[test] fn generated_bindings_are_separate()` in `src/servo/tests/build_outputs.rs` (fork header): asserts `concat!(env!("OUT_DIR"), "/script/ConcreteInheritTypes.rs")` and `…/script_webgpu/ConcreteInheritTypes.rs` both exist (`std::path::Path::exists`) and their contents differ.
- [ ] **Step 2:** Run it; expect FAIL if outputs still share `OUT_DIR`.
- [ ] **Step 3:** Make `src/servo/build.rs` call each former build script's logic with `out_dir.join("<module>")`; update every `include!(concat!(env!("OUT_DIR"), "/X"))` in the moved crates to `"/<module>/X"`. Each former `build.rs` body becomes a `fn <module>(out: &Path)` in `src/servo/build/<module>.rs` (`#[path]`-included from `build.rs`), keeping the original header.
- [ ] **Step 4:** Run the merges E–G; `check-matrix.sh` → PASS; the new test → PASS.
- [ ] **Step 5: Verify** `cargo metadata --no-deps --format-version 1 | grep -o '"name":"servo[^"]*"'` lists only `servo-capi`, `servo-capi-tests` and the six proc-macro packages.
- [ ] **Step 6: Commit** one per stage.

### Task 5: `satellite-macros` and manifest-dir fixes

**Files:**
- Create: `src/macros/Cargo.toml` (package `satellite-macros`, `proc-macro = true`, fork header), `src/macros/lib.rs` (fork header).
- Modify: the six proc-macro crates become modules of `src/macros/lib.rs` via `#[path]`; their `Cargo.toml`s are removed.
- Modify: `src/fonts/tests/font_context.rs:179`, `src/fonts/tests/font_template.rs:18`, `src/pixels/benches/load_from_memory.rs:12`.

**Interfaces:**
- Produces: `satellite_macros::{dom_struct, instrument (and the other servo_tracing attrs), JSTraceable, DenyPublicFields, AudioScheduledSourceNode, AudioNodeCommon, <config macro derives>}`; `satellite::tracing_macros` re-exports `satellite_macros`.

- [ ] **Step 1:** Build `src/macros/lib.rs`: each `#[proc_macro*]` fn must be at the crate root, so the six files become private modules with thin root wrappers (or `synstructure::decl_derive!` at root). Fail the build on a duplicate name rather than renaming silently; if two collide, prefix one with its old crate name and note it in the commit.
- [ ] **Step 2:** Rewrite all uses (`servo_tracing::` → `satellite_macros::`, `dom_struct::dom_struct`, `jstraceable_derive::`, `deny_public_fields::`, `servo_media_derive::`, `servo_config_macro::`) with the tool's extern-path mode. Emitted paths inside the macros that named merged crates (`crate::JSTraceable` is fine; any `::script_bindings::`/`::malloc_size_of::`) become `crate::<module>::` when the macro is only used inside `satellite`.
- [ ] **Step 3:** Replace `env!("CARGO_MANIFEST_DIR")` in the three files with a path built from `concat!(env!("CARGO_MANIFEST_DIR"), "/../fonts/tests/support/CSSTest")` (and the pixels equivalent).
- [ ] **Step 4:** `check-matrix.sh` → PASS; `scripts/test-unit.sh -p satellite -- 'fonts::'` → the `font_context`/`font_template` tests PASS; `cargo bench -p satellite --no-run` builds.
- [ ] **Step 5: Commit** `macros: Merge the proc-macro crates into satellite-macros`.

### Task 6: C API rename

**Files:** `ffi/capi/Cargo.toml:13,42` and its `[package.metadata.capi.header]`; `tests/capi/Cargo.toml`, `tests/capi/build.rs:52-163`; any `servo_capi` in `ffi/capi/**`, `tests/capi/**`, headers, CI.

- [ ] **Step 1:** Package `satellite-capi`, lib `satellite_capi`, capi library name `satellite_capi`, header subdirectory `satellite`; tests package `satellite-capi-tests`; `tests/capi/build.rs` links `satellite_capi` and its comments/paths follow. Exported C symbol names stay as they are unless they contain `servo_` — if they do, leave them and list them in the PR description as a follow-up (out of scope).
- [ ] **Step 2:** `scripts/test-unit.sh -p satellite-capi-tests` → PASS (runs `cargo cinstall`).
- [ ] **Step 3: Commit** `capi: Rename the C API library to satellite_capi`.

### Task 7: Scripts, CI, API-surface check, docs

**Files:** `scripts/lib/unit-test-crates.txt`, `scripts/lib/env.sh`, `scripts/lib/env.ps1`, `scripts/bootstrap.sh`, `scripts/bootstrap.ps1`, `scripts/test-unit.sh`, `scripts/test-unit.ps1`, `scripts/tests/run.sh`, `scripts/tests/run.ps1`, `.github/workflows/{linux,macos,linux-common,lint,auto-merge-updates}.yml`, `.github/release.yml`, `AGENTS.md`, `CONTRIBUTING.md`, `README.md`, `docs/*.md`, `CHANGELOG.md`, `src/servo/lib.rs`.
- Create: `src/servo/tests/api_surface.rs` (fork header), `src/servo/tests/api_surface.txt`.

- [ ] **Step 1: API-surface test (Review Focus 1).** Before editing `lib.rs` re-exports, generate `api_surface.txt` *from the `develop` checkout*: one line per public path embedders can name at the `satellite` root (from `cargo doc`'s `all.html` or `rustdoc --output-format json` if available on the pinned toolchain; otherwise a hand list of the `pub use` lines in `src/servo/lib.rs` plus `embedder_traits`' public items). The test compiles a `use satellite::<item>;` per line (generated with `include!` of a build-time list, or a plain hand-written test file of `use` statements) and fails if any path is gone or resolves to a module. Expect FAIL if any root module now shadows a glob item; fix by renaming the module, never the embedder path. Rename `satellite::servo_tracing` → `satellite::tracing_macros` (the one intended path change; list it in the CHANGELOG).
- [ ] **Step 2: Scripts.** `unit-test-crates.txt` = `satellite`, `satellite-macros`; every `servo-*` package name in the scripts and both test suites becomes its new name (`satellite`, `satellite-macros`, `satellite-capi`, …); `--features servo-script/foo`-style flags become `--features foo`. Update the expected outputs in `scripts/tests/run.sh` and `run.ps1` to match. Run `bash scripts/tests/run.sh` and `pwsh scripts/tests/run.ps1` → PASS.
- [ ] **Step 3: CI.** Replace package names in workflows; no job logic changes.
- [ ] **Step 4: Docs.** `AGENTS.md`: drop "the internal `servo-*` crates and the `Servo` Rust types keep their upstream names" (keep the types part), describe the flat `satellite::<module>` layout and `satellite-macros` in the layout table, add that upstream syncs are manual ports. `CHANGELOG.md` Unreleased → *Changed*: engine merged into one `satellite` crate with `satellite::<module>` paths; proc macros in `satellite-macros`; `satellite::servo_tracing` → `satellite::tracing_macros`; C library `servo_capi` → `satellite_capi`, header dir `satellite/`. Fix other docs that name `servo-*` packages.
- [ ] **Step 5: Full verification.** `scripts/fmt.sh`; `scripts/lint.sh` → PASS; `scripts/test-unit.sh` → PASS; `scripts/test-unit.sh --doc` → PASS; `check-matrix.sh` → PASS; `git grep -nE '"servo-[a-z]|servo_capi'` outside `tests/wpt/`, `CHANGELOG.md` history and `third_party/` → no hits.
- [ ] **Step 6: Commit** `satellite: Update scripts, CI and docs for the single satellite crate`.

### Task 8: CI on all platforms

- [ ] **Step 1:** Ask the owner before pushing. Then `git push -u origin feature/single-satellite-crate` and open a PR with `gh pr create --repo quinnjr/satellite --base develop` (body per `PULL_REQUEST_TEMPLATE.md`, `Testing:` line naming `check-matrix.sh`, unit, doc and embedding tests, ending with the Claude Code attribution line).
- [ ] **Step 2:** Watch Linux x86-64, Linux arm64, macOS and lint workflows; fix failures (expected: macOS-only `cfg` modules in `fonts`/media) in new commits until all are green. Do not merge; the owner merges.
