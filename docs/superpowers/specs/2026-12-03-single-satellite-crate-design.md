# Merge the engine into a single `satellite` crate

Date: 2026-12-03. Branch: `feature/single-satellite-crate` (worktree `../servo-worktrees/single-satellite-crate`).

## Intent

Satellite should not carry Servo branding in its packages. Today the engine is about
68 workspace packages: ~45 named `servo-*` (`servo-script`, `servo-url`,
`servo-media-webrtc`, …) plus `satellite` (`src/servo`), which is the embedding API.
Their library names (`servo_url`, `script`, `layout_api`, …) appear in `use`
paths throughout the tree.

The owner wants **one `satellite` package**, with each former crate as a sub-module
(`satellite::script`, `satellite::layout`, `satellite::url`, …). This is the first step of a
longer security-hardening effort whose next stage is replacing SpiderMonkey with
the Spacey engine; this project does not touch the JS engine.

## Goals

- One library package, `satellite`, holds all engine code that is a regular library
  crate today. Each former crate becomes a module named after its function,
  without a `servo` prefix.
- No workspace package or library name contains `servo`.
- `scripts/check.sh`, `scripts/lint.sh` (fmt, taplo, clippy `-D warnings`),
  `scripts/test-unit.sh`, `bash scripts/tests/run.sh`, `pwsh scripts/tests/run.ps1`
  and the embedding tests in `src/servo/tests` all pass, with the same feature
  sets they use today.
- The embedding API seen by embedders (`satellite::Servo`, `satellite::WebView`, …) keeps
  its current paths.
- `AGENTS.md`, `CONTRIBUTING.md`, `README.md`, `docs/` and `CHANGELOG.md` describe
  the new layout.

## Non-goals

- Renaming Rust types (`Servo`, `ServoBuilder`, `ServoUrl`, `ServoParser`, …).
  That is a separate API rename.
- Renaming directories under `src/`. Paths carry no branding; the files move only
  if the builder finds it makes the module tree clearer (see "Left to the builder").
- Renaming or vendoring external dependencies whose names contain `servo`
  (`servo_arc`, Stylo's crates, `mozjs`/`spacey-servo-js` re-exported as `js`).
- Any change to `third_party/spacey` (its own repository).
- Reducing `unsafe` or changing behaviour. This is a structural move only.

## Anti-goals

- A tree that compiles only with a feature combination different from today's.
  Every feature of today's `satellite` crate keeps its name and its effect.
- Hiding breakage with blanket `#![allow(...)]` at the crate root. Lint
  attributes that existed per crate (for example `#![deny(unsafe_code)]` in `net`
  and several `shared/*` crates, the `crown` attributes in `script`) move onto the
  matching module so they keep applying to the same code.
- Making former internals part of the public, documented embedding API by
  accident.

## Constraints found in the tree

- **Proc-macro crates must stay separate packages** (a Rust rule). There are six:
  `servo-config-macro`, `servo-deny-public-fields`, `servo-dom-struct`,
  `servo-jstraceable-derive`, `servo-tracing`, `servo-media-derive`. They emit
  paths such as `::js::conversions::…`; any emitted path that names a merged crate
  must be rewritten to `::satellite::<module>::…` (or `crate::…` where the macro is
  only used inside `satellite`).
- **Eight build scripts** must become one `build.rs` for `satellite`:
  `allocator`, `devtools`, `script` (57 lines), `script_bindings` (138 lines, runs
  the Python WebIDL codegen), `script_webcrypto`, `script_webgpu`,
  `shared/embedder`, `media/backends/ohos`. Generated files go to distinct
  sub-directories of `OUT_DIR` so their names cannot collide.
- **Inside each former crate, `crate::` changes meaning**: `crate::dom::…` in
  `script` becomes `crate::script::dom::…`. Every `crate::`, `$crate::`, and
  `super::` at a former crate root needs rewriting.
- **`#[macro_export]` macros** (about 14, in `config`, `malloc_size_of`,
  `media/audio`, `script`, `script_bindings`, `shared/canvas`, `shared/embedder`,
  `shared/profile`, `webxr/openxr`) all land at the `satellite` root and may collide.
- **Crate-level attributes** (`#![feature(register_tool)]`,
  `#![register_tool(crown)]`, `#![recursion_limit]`) can only be set at the
  `satellite` root.
- **Features**: each sub-crate's features (`net/aws-lc-rs`, `fonts/harfrust`,
  `script/brotli-compression-stream`, …) become `satellite` features or `cfg`s.
  Optional crates (`bluetooth`, `webgpu`, `webxr`, `media` backends,
  `default-resources`) become `#[cfg(feature = "…")]` modules.
- **Platform crates** (`media-gstreamer-render-android`, `-render-unix`,
  `media-ohos`, platform font backends) become `#[cfg(target_os = …)]` modules
  with target-specific dependencies in `satellite`'s `Cargo.toml`.
- **Other workspace members that depend on the engine crates** build against
  `satellite` afterwards: `tests/unit/*` (`malloc_size_of`, `profile`, `script`,
  `style`), `ffi/capi`, `tests/capi`, `src/media/examples`. `servo-xpath` cannot
  stay outside: `script` depends on it, so it must be merged.
- **Two module names collide with external crates** (`url`, `tracing`); see
  Decisions.
- **`env!("CARGO_MANIFEST_DIR")`** is used in `fonts` tests and a `pixels` bench;
  after the merge it points at `src/servo`, so those paths must be rebuilt from
  the file's own location.

## Known costs (accepted by the owner)

- **Compile time.** One crate is one compilation unit for type-checking: an edit
  to any module re-checks the whole engine, and Cargo loses crate-level
  parallelism. `script` alone is the largest crate today.
- **Upstream merges become manual ports.** Every upstream change to a merged crate
  lands on paths and `crate::` prefixes that no longer exist here.

## Approaches considered

1. **Rename packages to `satellite-*`, keep separate crates.** Mechanical, scriptable,
   re-runnable after upstream merges, no compile-time cost. Not chosen: the owner
   wants one package.
2. **Rename packages but keep old library names via `package =` aliases.** Small
   diff. Not chosen: the owner wants the module names changed too.
3. **One `satellite` package with sub-modules (chosen).** What the owner asked for.
   Done as a scripted move plus hand fixes, landed in stages so the tree builds
   after each stage.

## Decisions

- **Module names are flat at the `satellite` root**: the crate's current extern name
  (the dependency key other crates use) with any `servo_` prefix removed:
  `servo_url` → `satellite::url`, `net_traits` → `satellite::net_traits`,
  `servo_media` → `satellite::media`, `servo_media_audio` → `satellite::media_audio`.
  Exceptions: `media` (package `servo-media-thread`) → `satellite::media_thread`;
  `fonts`/`servo_fonts` (one package, two keys) → `satellite::fonts`.
  Inside `satellite`'s root `lib.rs`, the external `url` and `tracing` crates are
  written `::url` and `::tracing` to stay unambiguous. *(My call, replacing the
  nested `satellite::net::traits` idea: flat names make every rewrite a one-to-one
  path substitution and avoid collisions with existing sub-modules.)*
- **Every engine library crate is merged**, including `servo-xpath`, `servo-svg`,
  `servo-webvtt`, `servo-webdriver-server`, the media backends and
  `servo-default-resources`. Optional and platform crates become modules gated by
  the same `cfg` that gates the dependency today.
- **The six proc-macro crates merge into one package, `satellite-macros`** (lib
  `satellite_macros`, directory `src/macros`). `#[servo_tracing::instrument]` becomes
  `#[satellite_macros::instrument]`, and so on. *(My call.)*
- **Visibility:** each former crate is `#[doc(hidden)] pub mod`. This keeps the
  code compiling without a `dead_code` storm, keeps `tests/unit/*` and doc tests
  able to reach internals, and keeps them out of the documented API.
  *(My call.)*
- **Embedding API paths:** everything embedders import today stays at its
  `satellite::…` path, except re-exports whose name contains `servo`:
  `satellite::servo_tracing` → `satellite::tracing_macros` (re-export of `satellite_macros`).
  The `pub use embedder_traits::*` root glob stays; a check (plan task) proves
  that no new root module shadows a glob-imported name.
- **C API:** package `servo-capi` → `satellite-capi`, library `servo_capi` →
  `satellite_capi`, installed header directory `servo/` → `satellite/`;
  `servo-capi-tests` → `satellite-capi-tests`. It stays a separate package (it builds
  a `cdylib`). *(Owner's decision.)*
- **Other packages:** `servo-media-examples` → `satellite-media-examples` (stays a
  separate binary package). The `tests/unit/*_tests` packages keep their names
  and depend on `satellite`.
- **Order of work: top-down** through the dependency graph — `layout`, `script`
  and `constellation` first, leaf crates (`config`, `malloc_size_of`, …) last —
  so that every stage leaves `satellite` depending only on crates not yet merged and
  `scripts/check.sh` passes after each stage. The whole project merges to
  `develop` as one PR. *(Corrected from bottom-up, which creates a cycle.)*
- **Scripts:** `scripts/lib/unit-test-crates.txt` lists `satellite` and `satellite-macros`;
  `test-unit.sh -p` accepts `satellite`, `satellite-macros` and the `*_tests` packages.
  Tests for one former crate are selected with a nextest filter
  (`scripts/test-unit.sh -- 'net::'`). Both script suites' expectations are
  rewritten to the new package names, in bash and PowerShell. *(My call.)*
- **Platforms:** the work must pass the existing CI — Linux x86-64, Linux arm64,
  macOS, and the lint workflow — before it merges. *(Owner's decision.)* There is
  no Windows CI; the `[profile.dev.package.servo-script] codegen-units = 16`
  workaround moves to `[profile.dev.package.satellite]` and Windows is best-effort.
- **Documentation:** `AGENTS.md` drops "the internal `servo-*` crates … keep their
  upstream names", its layout table describes modules, and it explains that
  upstream merges are manual ports; `CHANGELOG.md` gets a *Changed* entry under
  Unreleased covering the module layout, `satellite-macros`, and the C library rename.

## Left to the builder

- Whether to move files so `src/` mirrors the module tree, or keep directories and
  use `#[path]`/`mod.rs` files at the new module roots.
- How to resolve `#[macro_export]` name collisions (rename, or convert to
  `pub(crate) use` macro re-exports).
- The exact merged `build.rs` structure.
- Tooling to do the mechanical rewrites (a throwaway script is fine; it does not
  need to live in `scripts/`).
