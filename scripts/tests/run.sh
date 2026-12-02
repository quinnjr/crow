#!/usr/bin/env bash
# Copyright (c) 2026 Joseph Quinn
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Tests for the scripts in `scripts/`. Most of them run a script with
# `CROW_DRY_RUN=1`, which prints the commands instead of running them, and
# check what was printed.

set -uo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
S="$ROOT/scripts"
PASSED=0
FAILED=0
OUT=""
ERR=""
STATUS=0
ERR_FILE="$(mktemp)"
TMP_DIRS=()
cleanup() { rm -rf "$ERR_FILE" "${TMP_DIRS[@]}"; }
trap cleanup EXIT

pass() { PASSED=$((PASSED + 1)); }
fail() {
    FAILED=$((FAILED + 1))
    printf 'FAIL: %s\n' "$1"
    shift
    printf '      %s\n' "$@"
}

# Runs a command in dry-run mode. Fills OUT, ERR and STATUS.
dry() {
    OUT="$(env -u CARGO_BUILD_RUSTC CROW_DRY_RUN=1 "$@" 2>"$ERR_FILE")"
    STATUS=$?
    ERR="$(cat "$ERR_FILE")"
}

expect_contains() {
    if [[ "$2" == *"$3"* ]]; then pass; else fail "$1" "expected to find: $3" "in: $2"; fi
}
expect_not_contains() {
    if [[ "$2" != *"$3"* ]]; then pass; else fail "$1" "expected not to find: $3" "in: $2"; fi
}
expect_ends_with() {
    if [[ "$2" == *"$3" ]]; then pass; else fail "$1" "expected to end with: $3" "in: $2"; fi
}
expect_status() {
    if [[ "$STATUS" == "$2" ]]; then pass; else fail "$1" "expected exit status $2, got $STATUS" "stderr: $ERR"; fi
}
# expect_count NAME HAYSTACK NEEDLE COUNT
expect_count() {
    local rest="$2" count=0
    while [[ "$rest" == *"$3"* ]]; do
        rest="${rest#*"$3"}"
        count=$((count + 1))
    done
    if [[ "$count" == "$4" ]]; then pass; else fail "$1" "expected $4 of: $3 (found $count)" "in: $2"; fi
}

DEFAULT_FEATURES='background_hang_monitor\ bluetooth\ default_web_features\ gamepad\ testbinding\ media-gstreamer'

# --- check.sh ---------------------------------------------------------------

dry "$S/check.sh"
expect_contains "check: runs cargo check" "$OUT" "cargo check --manifest-path"
expect_contains "check: uses the crow manifest" "$OUT" "$ROOT/components/servo/Cargo.toml"
expect_contains "check: default features" "$OUT" "--features $DEFAULT_FEATURES"

dry "$S/check.sh" --no-media
expect_not_contains "check --no-media: drops media-gstreamer" "$OUT" "media-gstreamer"
expect_contains "check --no-media: keeps the other features" "$OUT" "gamepad\\ testbinding"

dry "$S/check.sh" --features "a b"
expect_contains "check --features: appends to the defaults" "$OUT" 'testbinding\ media-gstreamer\ a\ b'

dry "$S/check.sh" --features=c
expect_contains "check --features=: appends to the defaults" "$OUT" 'media-gstreamer\ c'

dry "$S/check.sh" -p servo-url
expect_contains "check -p: passes the package" "$OUT" "-p servo-url"
expect_not_contains "check -p: no default features" "$OUT" "--features"

dry "$S/check.sh" -p servo-url --features x
expect_contains "check -p --features: keeps the given feature" "$OUT" "--features x"
expect_not_contains "check -p --features: no default features" "$OUT" "bluetooth"

dry "$S/check.sh" --manifest-path /tmp/Cargo.toml
expect_count "check --manifest-path: only the caller's manifest" "$OUT" "--manifest-path" 1

dry "$S/check.sh" "a path/with spaces"
expect_contains "check: arguments with spaces stay one argument" "$OUT" 'a\ path/with\ spaces'

(cd /tmp && env -u CARGO_BUILD_RUSTC CROW_DRY_RUN=1 "$S/check.sh") >"$ERR_FILE" 2>/dev/null
expect_contains "check: works from another directory" "$(cat "$ERR_FILE")" "$ROOT/components/servo/Cargo.toml"

(cd "$S/lib" && env -u CARGO_BUILD_RUSTC CROW_DRY_RUN=1 ../check.sh) >"$ERR_FILE" 2>/dev/null
expect_contains "check: works through a relative path" "$(cat "$ERR_FILE")" "$ROOT/components/servo/Cargo.toml"

dry "$S/check.sh" --help
expect_status "check --help: exits 0" 0
expect_contains "check --help: prints usage" "$OUT" "Usage"
expect_not_contains "check --help: does not run cargo" "$OUT" "--manifest-path"

# --- build.sh ---------------------------------------------------------------

dry "$S/build.sh"
expect_contains "build: runs cargo build" "$OUT" "cargo build"
expect_contains "build: records timings" "$OUT" "--timings"
expect_not_contains "build: dev profile by default" "$OUT" "--release"
expect_contains "build: says crown is disabled" "$ERR" "crown disabled"

dry "$S/build.sh" -r
expect_contains "build -r: release profile" "$OUT" "--release"

dry "$S/build.sh" --profile production
expect_contains "build --profile: named profile" "$OUT" "--profile production"

dry "$S/build.sh" --profile=production
expect_contains "build --profile=: named profile" "$OUT" "--profile production"

dry "$S/build.sh" --use-crown
expect_contains "build --use-crown: adds the crown feature" "$OUT" 'media-gstreamer\ crown'
expect_contains "build --use-crown: says crown is enabled" "$ERR" "crown enabled"

OUT="$(CARGO_BUILD_RUSTC=other CROW_DRY_RUN=1 "$S/build.sh" --use-crown 2>"$ERR_FILE")"
STATUS=$?
ERR="$(cat "$ERR_FILE")"
expect_status "build --use-crown: conflicting CARGO_BUILD_RUSTC fails" 1
expect_contains "build --use-crown: names the variable" "$ERR" "CARGO_BUILD_RUSTC"
expect_not_contains "build --use-crown: conflict does not run cargo" "$OUT" "cargo build"

dry "$S/build.sh" --locked -j 4
expect_contains "build: passes other arguments to cargo" "$OUT" "--locked -j 4"

# --- clippy.sh --------------------------------------------------------------

CLIPPY_FLAGS='--deny=clippy::disallowed_types --warn=clippy::redundant-clone -D warnings'

dry "$S/clippy.sh"
expect_contains "clippy: runs cargo clippy" "$OUT" "cargo clippy"
expect_ends_with "clippy: denies warnings" "${OUT% }" "-- $CLIPPY_FLAGS"

dry "$S/clippy.sh" -- -A clippy::foo
expect_contains "clippy --: keeps the caller's lint flags first" "$OUT" "-- -A clippy::foo $CLIPPY_FLAGS"
expect_count "clippy --: one separator" "$OUT" " -- " 1

# --- doc.sh and clean.sh ----------------------------------------------------

dry "$S/doc.sh"
expect_contains "doc: runs cargo doc" "$OUT" "cargo doc"
expect_contains "doc: library only" "$OUT" "--lib"
expect_contains "doc: keeps going" "$OUT" "--keep-going"

dry "$S/clean.sh"
expect_contains "clean: runs cargo clean on the workspace" "$OUT" "cargo clean --manifest-path $ROOT/Cargo.toml"

# --- fmt.sh and lint.sh -----------------------------------------------------

RUSTFMT_ARGS='--config unstable_features=true --config binop_separator=Back --config imports_granularity=Module --config group_imports=StdExternalCrate'

dry "$S/fmt.sh"
expect_contains "fmt: formats Rust with the unstable options" "$OUT" "cargo fmt --all -- $RUSTFMT_ARGS"
expect_contains "fmt: formats TOML" "$OUT" "taplo fmt"
expect_not_contains "fmt: writes changes" "$OUT" "--check"

dry "$S/lint.sh"
expect_contains "lint: checks Rust formatting" "$OUT" "cargo fmt --all -- $RUSTFMT_ARGS --check"
expect_contains "lint: checks TOML formatting" "$OUT" "taplo fmt --check"
expect_contains "lint: runs clippy" "$OUT" "cargo clippy"
expect_contains "lint: denies warnings" "$OUT" "-D warnings"
expect_not_contains "lint: no globs for deleted Python" "$OUT" "python"

dry "$S/lint.sh" --locked
expect_contains "lint: passes arguments to clippy" "$OUT" "--locked -- --deny"

# All three checks run even when the first one fails, and the failure is
# reported. Uses a fake `cargo` and `taplo` that log how they were called.
FAKE_BIN="$(mktemp -d)"
TMP_DIRS+=("$FAKE_BIN")
cat >"$FAKE_BIN/cargo" <<FAKE
#!/usr/bin/env bash
echo "cargo \$*" >>"$FAKE_BIN/log"
[[ "\$1" != "fmt" ]]
FAKE
cat >"$FAKE_BIN/taplo" <<FAKE
#!/usr/bin/env bash
echo "taplo \$*" >>"$FAKE_BIN/log"
FAKE
chmod +x "$FAKE_BIN/cargo" "$FAKE_BIN/taplo"
OUT="$(PATH="$FAKE_BIN:$PATH" env -u CARGO_BUILD_RUSTC -u CROW_DRY_RUN "$S/lint.sh" 2>&1)"
STATUS=$?
ERR="$OUT"
LOG="$(cat "$FAKE_BIN/log" 2>/dev/null)"
expect_status "lint: fails when rustfmt fails" 1
expect_contains "lint: ran rustfmt" "$LOG" "cargo fmt"
expect_contains "lint: still ran taplo" "$LOG" "taplo fmt --check"
expect_contains "lint: still ran clippy" "$LOG" "cargo clippy"
expect_contains "lint: reports the failed step" "$OUT" "rustfmt: FAILED"
expect_contains "lint: reports the passing steps" "$OUT" "clippy: ok"

# --- test-unit.sh -----------------------------------------------------------

dry "$S/test-unit.sh" -p servo-url
expect_contains "test-unit -p: runs nextest" "$OUT" "cargo nextest run"
expect_contains "test-unit -p: self-contained crate keeps its name" "$OUT" "-p servo-url "
expect_contains "test-unit -p: does not stop at the first failure" "$OUT" "--no-fail-fast"
expect_not_contains "test-unit -p: no _tests suffix" "$OUT" "servo-url_tests"
expect_not_contains "test-unit -p: no features" "$OUT" "--features"

dry "$S/test-unit.sh" -p script
expect_contains "test-unit -p: tests/unit crate gets the _tests suffix" "$OUT" "-p script_tests"

dry "$S/test-unit.sh"
expect_contains "test-unit: includes the crow crate" "$OUT" "-p crow "
expect_contains "test-unit: includes self-contained crates" "$OUT" "-p servo-net "
expect_contains "test-unit: includes tests/unit crates" "$OUT" "-p style_tests"
expect_not_contains "test-unit: no features" "$OUT" "--features"

dry "$S/test-unit.sh" --doc -p servo-url
expect_contains "test-unit --doc: runs cargo test --doc" "$OUT" "cargo test --doc"
expect_not_contains "test-unit --doc: does not use nextest" "$OUT" "nextest"

dry "$S/test-unit.sh" --profile checked-release --nextest-profile ci
expect_contains "test-unit --profile: cargo profile for nextest" "$OUT" "--cargo-profile checked-release"
expect_contains "test-unit --nextest-profile: nextest profile" "$OUT" "--profile ci"

dry "$S/test-unit.sh" --profile checked-release --doc
expect_contains "test-unit --doc --profile: cargo profile" "$OUT" "--profile checked-release"

dry "$S/test-unit.sh" -r -p servo-url
expect_contains "test-unit -r: release profile" "$OUT" "--release"

dry "$S/test-unit.sh" --no-run
expect_not_contains "test-unit --no-run: no --no-fail-fast" "$OUT" "--no-fail-fast"

printf '%s passed, %s failed\n' "$PASSED" "$FAILED"
[[ "$FAILED" == 0 ]]
