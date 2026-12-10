# Changelog

All notable changes to Crow are recorded in this file. It covers changes made
in this fork only. For the history of the engine before the fork, see
[Servo's releases](https://github.com/servo/servo/releases).

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).
Crow has not made a release yet, so everything so far is under "Unreleased".

## [Unreleased]

Crow forked from Servo 0.9.0, at upstream commit `1a23561f3fd` (dated 2026-12-01).

### Added

- Canvas fingerprinting protection, off by default. The
  `privacy_canvas_fingerprint_protection` pref selects `off`, `noise`, or
  `block`. `noise` adds sparse keyed noise to pixels that script reads back
  (`toDataURL`, `toBlob`, `getImageData`, `OffscreenCanvas.convertToBlob`, and
  WebGL `readPixels`, including into pixel pack buffers) and scales
  `measureText` results by small factors keyed by the system fonts that
  draw the text. `block` returns black pixels
  instead, transparent unless the surface has no alpha. Results are stable for
  a site within a session and differ across top-level sites, also for the same
  third-party frame. The noise
  depends on each pixel's value, not its position, so shifted or repeated
  reads of the same content give the same bytes. `noise` stops scripts that
  hash what they read back; a script written to undo it, by reading back
  colours it drew itself or by averaging, can remove much of it, so use
  `block` where that matters. Text is drawn at its exact width, so in
  `noise` mode a script can also find a text's exact width from where it
  draws, as with `textAlign` or `fillText`'s `maxWidth`, rather than from
  `measureText`. Frames whose top-level site is not known get
  `block` for pixels and text metrics rounded to a sixteenth of the font size,
  at least a whole pixel, or to six significant bits, whichever is coarser,
  and WebGL `readPixels` of
  integer, floating-point, packed 16-bit (such as `UNSIGNED_SHORT_5_6_5`)
  and two-channel formats reads back as in `block`. In both modes, GPU output
  read from buffers (WebGL 2 transform feedback via `getBufferSubData`, and
  WebGPU storage, query, and texture data via `mapAsync`) reads back as
  zeroes, WebGL 2 occlusion queries always report that samples passed,
  `WEBGL_debug_renderer_info` reports a masked renderer, and
  `GPUAdapterInfo` strings are empty and its subgroup sizes span the
  widest range allowed. The mode can be changed at runtime, also
  in multiprocess mode.
- The `privacy_fingerprinting_key` pref, the secret behind fingerprinting
  protection keys. Setting it to 0 keeps the key in use, or picks a random
  one if there is none yet; embedders can store their own to keep results
  stable across restarts, or set a new one to change them.
- A font allowlist against font fingerprinting, off by default. With
  `privacy_font_allowlist_enabled`, a font family that a page names in CSS,
  or the family of a face it names in `@font-face` `local()`, only matches a
  system font if it is on `privacy_font_allowlist` (comma-separated; empty
  means a built-in list of common families). Web fonts, generic families, and fallback fonts for
  missing characters are not affected.
- `AGENTS.md`, with guidance for AI coding agents working in the repository.
- `docs/MISSING_FEATURES_BASELINE.md`, a baseline of missing web platform
  features recorded before AI-assisted development began.
- A Credits section in the README that attributes the engine to the Servo
  Project Developers.
- This changelog.
- `GOVERNANCE.md`, which states that Crow is run by a single maintainer acting
  as benevolent dictator, with no committees, voting, or public comment
  periods. Optional RFCs can be filed as GitHub issues.
- The [Spacey](https://github.com/quinnjr/spacey) JavaScript engine, as a git
  submodule at `third_party/spacey`. Clone with `--recurse-submodules`, or run
  `git submodule update --init` in an existing checkout or new worktree.
- The `js_spacey_enabled` preference, off by default. When it is set, classic
  scripts are evaluated by Spacey instead of SpiderMonkey. Scripts run by
  Spacey cannot reach the DOM yet.

### Changed

- WebGL 2 reports `MAX_COLOR_ATTACHMENTS` as no more than `MAX_DRAW_BUFFERS`,
  with or without fingerprinting protection, so that every color attachment
  can be cleared before its first use. On drivers that offer more color
  attachments than draw buffers, the extra attachments are no longer
  available.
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
- Worktrees now live in `.worktrees/` at the root of the main checkout, in
  place of a `servo-worktrees` directory next to it. Git ignores `.worktrees/`.
- The `js` dependency is Spacey's `spacey-servo-js` crate in place of `mozjs`.
  It re-exports SpiderMonkey's JSAPI for the DOM bindings and adds the Spacey
  engine.
- The build scripts build the `crow` crate with the engine features that
  servoshell used to enable (`background_hang_monitor`, `bluetooth`,
  `default_web_features`, `gamepad`, `testbinding`, and `media-gstreamer`).
- Builds, checks, lints, and tests run through bash scripts in `scripts/`
  (`build.sh`, `check.sh`, `clippy.sh`, `fmt.sh`, `lint.sh`, `test-unit.sh`,
  `doc.sh`, `clean.sh`, `bootstrap.sh`) in place of `./mach`. They support
  Linux, macOS, and WSL. Each has a PowerShell version (`build.ps1` and so on)
  with the same flags, for Windows. `bootstrap.ps1` installs the winget
  packages and GStreamer that `./mach bootstrap` installed. The PowerShell
  scripts have not been tested on Windows yet.
- `scripts/lint.sh` replaces `./mach test-tidy`. It checks formatting with
  `cargo fmt` and `taplo`, and runs clippy with `-D warnings`.
- The `script_bindings` build script finds Python through the `PYTHON3`
  environment variable, then `python3`, then `python`. It no longer uses `uv`.
- CI runs the Linux unit tests and the lints on pull requests and pushes. The
  merge queue and manual runs add macOS arm64, the MSRV build, and the C API
  tests.
- CI fetches submodules and runs on pushes to `develop` as well as `main`.
- The minimum supported Rust version is 1.100.1, up from 1.88.0, and the
  pinned toolchain is 1.100.1, up from 1.99.1. Run `scripts/bootstrap.sh` after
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

- `./mach` and all Python build tooling: the `python/` directory, the `uv`
  environment (`pyproject.toml`, `uv.lock`, `.python-version`), and the Python
  scripts in `etc/`. A system `python3` is still needed at build time, for the
  WebIDL bindings generator and Stylo.
- The tidy linter's checks for license headers, WebIDL files, `Cargo.lock`,
  specification links, shell scripts, and `cargo deny`.
- Windows CI, and the build instructions for Android and OpenHarmony. The
  scripts don't set up cross-compilation.
- The `try` workflows, the coverage job, and the book export workflow.
- The mach commands `update-wpt`, `update-webgl`, `update-webgpu`,
  `update-hsts-preload`, `update-pub-domains`, `clean-nightlies`,
  `clean-cargo-cache`, `coverage-report`, `rustc`, `cargo-fix`, `fetch`, and
  `try`, and the sanitizer and coverage build modes.
- The `.servobuild` configuration file. Set `RUSTFLAGS` or pass cargo
  arguments to the scripts instead.
- The scripts that generated `unicode_block.rs`, `full_width.rs`, and the
  cookie tests in `src/net/tests`. Those files are now maintained by
  hand.
- servoshell, the browser application, and everything that existed only for
  it. The repository builds the engine as a library, and the Web Platform
  Tests can no longer be run here.
- The dev container setup.
- `.github/FUNDING.yml` and `.github/CODEOWNERS`, which named the Servo
  project's funding accounts and reviewers.
- Unused license, duplicate-crate, and advisory exceptions in `deny.toml`.

### Fixed

- WebGL 2 `readPixels` into an array could make the WebGL thread write past
  its buffer when an earlier `readPixels` into a pixel pack buffer had set
  `PACK_ROW_LENGTH`, `PACK_SKIP_ROWS`, or `PACK_SKIP_PIXELS`. Web content could
  use this to corrupt memory.
- WebGL 1 `readPixels` with a negative `y` put rows at the wrong offset when
  `PACK_ALIGNMENT` padded them.
- `toDataURL` and `toBlob` of a WebGL 2 canvas returned the wrong image while a
  pixel pack buffer was bound.
- `toDataURL` and `toBlob` of a WebGL canvas returned the contents of the bound
  framebuffer object, at its size, instead of the drawing buffer, and
  failed after `readBuffer(NONE)` on the default framebuffer.
- WebGL 2 `readPixels` and `copyTexImage2D` checked the framebuffer bound to
  `DRAW_FRAMEBUFFER` instead of `READ_FRAMEBUFFER`, which they read from.
- WebGL 2 `getParameter` for `PACK_ROW_LENGTH`, `PACK_SKIP_ROWS`, and
  `PACK_SKIP_PIXELS` returned 0 instead of the values the page set.
- Resizing a WebGL 2 canvas bound the draw framebuffer for reading too, so
  later reads came from the wrong framebuffer.
- WebGL 2 `getParameter(DRAW_BUFFER0)` on the default framebuffer returned its
  read buffer, and `getParameter(IMPLEMENTATION_COLOR_READ_FORMAT)` and
  `IMPLEMENTATION_COLOR_READ_TYPE` checked the draw framebuffer's completeness.
- An integer preference above `i64::MAX`, given as JSON or a string, was read
  as a float and could not be set.
- A float preference given as an integer, as JSON or a string, could not be
  set.
- WebGL 2 `getBufferSubData` now fails with `INVALID_OPERATION` for
  `TRANSFORM_FEEDBACK_BUFFER` while any transform feedback is active.
- `@font-face` `local()` sources now match an installed face by its full
  font name or PostScript name, ignoring ASCII case, as the specification
  requires, rather than by family name.
- `getImageData` of a rectangle that runs past the canvas edge returned
  its pixels packed at the start of the result, and `putImageData` put
  pixels at the wrong place when the dirty rectangle or the canvas edge
  clipped them. Each pixel is now at its place.
- WebGL 2 `copyTexImage2D` and `copyTexSubImage2D` now fail with
  `INVALID_OPERATION` after `readBuffer(NONE)` on the default framebuffer.
- `putImageData` now throws an `InvalidStateError` for image data whose
  buffer is detached, as the specification requires, rather than reading
  an empty buffer.
- Shared workers are now partitioned by top-level site also when the
  top-level document is in another process.
- WebGL 2 `pauseTransformFeedback` now pauses: it set the wrong flag, so
  `resumeTransformFeedback` and binding another transform feedback object
  while paused failed with `INVALID_OPERATION`.
- WebGL 2 `deleteTransformFeedback` no longer unbinds the current
  transform feedback object when another one is deleted.
- WebGL 2 now models the default transform feedback object:
  `bindTransformFeedback(TRANSFORM_FEEDBACK, null)` and deleting the bound
  object bind it, and `beginTransformFeedback` works on it rather than
  failing with `INVALID_OPERATION`. Binding fails while the current object
  is active and not paused.
- WebGL 2 `readPixels` could crash the content process when large
  `PACK_ROW_LENGTH` and `PACK_SKIP_ROWS` values made its offsets overflow,
  or, with overflow checks on, when `x` or `y` was `-2147483648`. The same
  origin no longer crashes `getImageData` or WebGL 1 `readPixels` either,
  nor does a width or height of `-2147483648` crash `getImageData` or
  `putImageData`.
- WebGL 2 `readPixels`, `bufferData`, `bufferSubData`, `getBufferSubData`, and
  texture uploads with a source offset crashed the content process when given
  a `DataView`. A `DataView` now counts as bytes.
- WebGL 2 `readPixels`, `copyTexImage2D`, and `copyTexSubImage2D` from a
  framebuffer with a multisampled renderbuffer now fail with
  `INVALID_OPERATION`, as the specification requires, instead of sending the
  read to GL.
- `scripts/bootstrap.sh` no longer stops on Ubuntu 26.04, where apt still
  knows `libgstreamer-plugins-good1.0-dev` but can't install it. It now leaves
  out the packages that apt says it has no candidate for or can't find, and
  installs `libgstreamer-plugins-extra1.0-dev`, which replaces it, where that
  exists. Any other apt problem, such as a dependency conflict, still stops
  the install with apt's own error.
- Unit tests pass the engine features when the `crow` crate is among the
  packages under test, so they cover WebGL, WebGPU and the other optional
  features again. The other scripts do the same: with `-p`, the features go to
  the `crow` crate as `crow/<feature>` when it is one of the packages.
- Code that clippy rejects under Rust 1.100.1: redundant clones, `if` blocks
  that only return `true` or `false`, two index loops, and lint expectations
  that no longer apply. Behaviour is unchanged.

[Unreleased]: https://github.com/quinnjr/crow/compare/main...develop
