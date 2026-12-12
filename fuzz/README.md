<!--
Copyright (c) 2026 Joseph Quinn

This Source Code Form is subject to the terms of the Mozilla Public
License, v. 2.0. If a copy of the MPL was not distributed with this
file, You can obtain one at https://mozilla.org/MPL/2.0/.
-->

# Fuzzing

The fuzz targets in this directory feed generated input to the parts of the
engine that parse what web content controls. They use
[cargo-fuzz](https://github.com/rust-fuzz/cargo-fuzz) and libFuzzer.

| Target | What it parses | What counts as a bug |
|--------|----------------|----------------------|
| `url_parse` | URLs, alone and against several bases, through `ServoUrl` | A panic, or a URL whose serialization does not parse back to itself |
| `webvtt_parse` | WebVTT text tracks | A panic, or other cues when the file arrives in chunks than when it arrives at once |
| `xpath_parse` | XPath expressions, in HTML and XML documents, with and without a namespace resolver | A panic |

Every target also fails on a sanitizer error, a debug assertion, an integer
overflow, an input that runs for more than 10 seconds, or one that uses more
than 4 GiB of memory.

## Setup

cargo-fuzz needs a nightly toolchain, and a C++ compiler for libFuzzer:

```sh
rustup toolchain install nightly
cargo +nightly install cargo-fuzz --locked
```

To use a pinned nightly, set `SATELLITE_FUZZ_TOOLCHAIN`, for example
`SATELLITE_FUZZ_TOOLCHAIN=nightly-2026-12-01`.

## Running

Use `scripts/fuzz.sh` (or `scripts\fuzz.ps1` on Windows). It passes the
defaults described below.

```sh
scripts/fuzz.sh list                    # the targets
scripts/fuzz.sh run url_parse           # fuzz until a crash or Ctrl-C
scripts/fuzz.sh run url_parse -j 8      # with 8 processes
scripts/fuzz.sh run url_parse --time 600
scripts/fuzz.sh smoke                   # each target for 60 seconds
scripts/fuzz.sh run url_parse -- -max_len=256   # libFuzzer flags go after --
```

A crash leaves its input in `fuzz/artifacts/<target>/` and prints the command
that reproduces it. To shrink it to a minimal input first:

```sh
scripts/fuzz.sh tmin url_parse fuzz/artifacts/url_parse/crash-<hash>
```

## Defaults

- **Sanitizer:** AddressSanitizer. Pick another with `--sanitizer leak`,
  `memory`, `thread`, or `none`. MemorySanitizer also needs a standard library
  built with it, which `cargo fuzz run --build-std` does; the script does not
  pass that flag, so run cargo-fuzz directly for it.
- **Build:** optimized, with debug assertions and overflow checks, and line
  tables for readable stack traces. `--no-debug-assertions` turns the checks
  off.
- **libFuzzer flags:** `-timeout=10 -rss_limit_mb=4096 -malloc_limit_mb=4096
  -print_final_stats=1`, then the target's dictionary, then the flags in
  `options/<target>.options`, then any flags given after `--`. Later flags win.
- **Corpus:** new inputs go to `corpus/<target>/`, which is not committed.
  The seeds in `seeds/<target>/` are read on every run and never changed.
- **Leaks:** reports use the suppressions in
  `support/suppressed_leaks_for_asan.txt`, the same as for the unit tests.

## Layout

| Path | Contents |
|------|----------|
| `fuzz_targets/<target>.rs` | The targets. Each reads the whole input as its text, so that seeds and dictionary entries mean what they say. |
| `dictionaries/<target>.dict` | Tokens of the input's syntax, in [libFuzzer's format](https://llvm.org/docs/LibFuzzer.html#dictionaries) |
| `options/<target>.options` | libFuzzer flags for one target, one per line, such as `-max_len` |
| `seeds/<target>/` | Hand-written inputs that start the corpus. Committed. |
| `corpus/`, `artifacts/`, `coverage/` | Made by fuzzing. Not committed. |

This crate is a workspace of its own, with its own `Cargo.lock`, because it is
built with a nightly toolchain and sanitizer flags. The main workspace
excludes it.

## Adding a target

1. Add `fuzz_targets/<target>.rs`, with the license header, and a `[[bin]]`
   entry for it in `Cargo.toml`. Prefer a parser or decoder that takes input
   from web content and needs no running engine.
2. Add a dictionary, an options file with at least `-max_len`, and a few seeds.
   `bash scripts/tests/run.sh` checks that all three exist.
3. Run `scripts/fuzz.sh smoke <target>` to check it, and fix or report what it
   finds before you commit it.

When you fix a bug that fuzzing found, add the minimized input to
`seeds/<target>/` and a regression test to the crate that had the bug.

## Scheduled fuzzing

`.github/workflows/fuzz.yml` fuzzes every target each night at 04:00 UTC, for
30 minutes per target, in parallel jobs that use one fuzzing process per core.
Each job first builds the whole `satellite` crate with the sanitizer, which takes
much longer than the fuzzing, so a job may run for up to three hours.
New targets are picked up without changing the workflow. The corpus each run
grows is cached and starts the next run. A crash fails that target's job and
uploads its input as the `fuzz-crash-<target>` artifact; the job summary says
how to reproduce it.

To run it by hand, with other targets or another time limit (up to an hour):

```sh
gh workflow run fuzz.yml --repo quinnjr/satellite -f seconds=600 -f targets="url_parse"
```

GitHub runs scheduled workflows only from the default branch, `develop`.

## Coverage

```sh
scripts/fuzz.sh coverage url_parse
```

This writes `coverage/url_parse/coverage.profdata`. Use
`cargo +nightly cov -- show` (from `cargo-binutils`) or `llvm-cov show` with the
instrumented binary under `target/` to read it, to see which code the corpus
does not reach.
