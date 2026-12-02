# Changelog

All notable changes to Crow are recorded in this file. It covers changes made
in this fork only. For the history of the engine before the fork, see
[Servo's releases](https://github.com/servo/servo/releases).

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).
Crow has not made a release yet, so everything so far is under "Unreleased".

## [Unreleased]

Crow forked from Servo 0.9.0, at upstream commit `1a23561f3fd` (dated 2026-12-01).

### Added

- `AGENTS.md`, with guidance for AI coding agents working in the repository.
- `docs/MISSING_FEATURES_BASELINE.md`, a baseline of missing web platform
  features recorded before AI-assisted development began.
- A Credits section in the README that attributes the engine to the Servo
  Project Developers.
- This changelog.
- The [Spacey](https://github.com/quinnjr/spacey) JavaScript engine, as a git
  submodule at `third_party/spacey`. Clone with `--recurse-submodules`, or run
  `git submodule update --init` in an existing checkout or new worktree.
- The `js_spacey_enabled` preference, off by default. When it is set, classic
  scripts are evaluated by Spacey instead of SpiderMonkey. Scripts run by
  Spacey cannot reach the DOM yet.

### Changed

- The project is now called Crow. The embedding crate `servo` is renamed to
  `crow`, so embedders write `use crow::{...}`. The internal `servo-*` crates,
  the `Servo` and `ServoBuilder` types, and the C API symbols keep their names.
- The default user-agent string reports `Crow/<version>` in place of
  `Servo/<version>`, and devtools reports the brand name `Crow`.
- The GitHub repository moved from `quinnjr/servo` to `quinnjr/crow`, and its
  default branch is `develop`.
- The README and `CONTRIBUTING.md` describe Crow as an AI-assisted fork of
  Servo that is not intended to be upstreamed.
- Contributor documentation is rewritten for the fork: git-flow branching,
  one git worktree per branch, and pull requests against `develop`.
- `./mach test-tidy` accepts commits with a `Co-Authored-By: Claude` trailer.
- The `js` dependency is Spacey's `spacey-servo-js` crate in place of `mozjs`.
  It re-exports SpiderMonkey's JSAPI for the DOM bindings and adds the Spacey
  engine.
- `./mach` builds the `crow` crate with the engine features that servoshell
  used to enable (`background_hang_monitor`, `bluetooth`,
  `default_web_features`, `gamepad`, `testbinding`, and `no-wgl` on Windows).
- CI fetches submodules and runs on pushes to `develop` as well as `main`.
- The minimum supported Rust version is 1.100.1, up from 1.88.0, and the
  pinned toolchain is 1.100.1, up from 1.99.1. Run `./mach bootstrap` after
  updating to rebuild `crown` for the new toolchain.
- SVG images are parsed and rasterized by
  [skia-rs](https://github.com/quinnjr/skia-rs) in place of `resvg`, `usvg`
  and `tiny-skia`. Visible differences: an SVG with no size and no `viewBox`
  is 300x150, as in other browsers; SVG text has no shaping or per-character
  font fallback; filter primitives other than `feGaussianBlur`, `feOffset`
  and `feDropShadow` are ignored, as is a filter with more than 16
  primitives; gzipped `.svgz` is not decoded; an SVG whose width or height
  is 0 is not drawn; elements nested deeper than 128 levels make the image
  fail to load; an embedded `<image>` is drawn only when it is a PNG, JPEG
  or GIF of at most 2^25 pixels; and a `<style>` sheet keeps at most 1024
  rules, ignoring selectors with more than 32 parts. Rasterizing one SVG image stops after two seconds or a fixed
  amount of pixel work, leaving out the elements not drawn by then, so a
  hostile document cannot occupy the engine indefinitely.
- `FontResolver` in `servo-net-traits` no longer uses `usvg` types. It takes
  an `SvgFontRequest` and returns an `SvgFontFace`: the font file, shared
  rather than copied, and the face's index in it.
- The engine crates moved from `components/` to `src/`, each at the same
  relative path, so `components/script` is now `src/script`. Crate names are
  unchanged. Upstream Servo still uses `components/`.

### Removed

- servoshell, the browser application, and everything that existed only for
  it. The repository builds the engine as a library, and the Web Platform
  Tests can no longer be run here.
- The dev container setup.
- `.github/FUNDING.yml` and `.github/CODEOWNERS`, which named the Servo
  project's funding accounts and reviewers.
- Unused license, duplicate-crate, and advisory exceptions in `deny.toml`.

### Fixed

- `./mach test-unit` passes the same engine features when the `crow` crate is
  among the packages under test, so unit tests cover WebGL, WebGPU and the
  other optional features again.
- Code that clippy rejects under Rust 1.100.1: redundant clones, `if` blocks
  that only return `true` or `false`, two index loops, and lint expectations
  that no longer apply. Behaviour is unchanged.

[Unreleased]: https://github.com/quinnjr/crow/compare/main...develop
