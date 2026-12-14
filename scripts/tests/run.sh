#!/usr/bin/env bash
# Copyright (c) 2026 Joseph Quinn
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Tests for the scripts in `scripts/`. Most of them run a script with
# `SATELLITE_DRY_RUN=1`, which prints the commands instead of running them, and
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
    OUT="$(env -u CARGO_BUILD_RUSTC SATELLITE_DRY_RUN=1 "$@" 2>"$ERR_FILE")"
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
expect_contains "check: uses the satellite manifest" "$OUT" "$ROOT/src/servo/Cargo.toml"
expect_contains "check: default features" "$OUT" "--features $DEFAULT_FEATURES"

dry "$S/check.sh" --no-media
expect_not_contains "check --no-media: drops media-gstreamer" "$OUT" "media-gstreamer"
expect_contains "check --no-media: keeps the other features" "$OUT" "gamepad\\ testbinding"

dry "$S/check.sh" --features "a b"
expect_contains "check --features: appends to the defaults" "$OUT" 'testbinding\ media-gstreamer\ a\ b'

dry "$S/check.sh" --features=c
expect_contains "check --features=: appends to the defaults" "$OUT" 'media-gstreamer\ c'

dry "$S/check.sh" -p satellite-macros
expect_contains "check -p: passes the package" "$OUT" "-p satellite-macros"
expect_not_contains "check -p: no default features" "$OUT" "--features"

dry "$S/check.sh" -p satellite-macros --features x
expect_contains "check -p --features: keeps the given feature" "$OUT" "--features x"
expect_not_contains "check -p --features: no default features" "$OUT" "bluetooth"

# With -p, features can only be given for the satellite crate, so when satellite is one
# of the packages its features are named satellite/<feature>.
dry "$S/check.sh" -p satellite -p satellite-macros
expect_contains "check -p satellite: the engine features, for satellite" "$OUT" '--features satellite/background_hang_monitor\ satellite/bluetooth'
expect_contains "check -p satellite: all the default features" "$OUT" "satellite/media-gstreamer"

dry "$S/check.sh" -p satellite-macros --package=satellite --no-media --features foo
expect_contains "check --package=satellite: the caller's features, for satellite" "$OUT" "satellite/foo"
expect_not_contains "check -p satellite --no-media: no media feature" "$OUT" "media-gstreamer"

# Cargo's -pNAME form selects a package too.
dry "$S/check.sh" -psatellite
expect_contains "check -psatellite: the engine features, for satellite" "$OUT" "satellite/bluetooth"
expect_contains "check -psatellite: passed to cargo as -p satellite" "$OUT" "-p satellite"

# A feature that already names its crate keeps its name.
dry "$S/check.sh" -p satellite --features stylo/foo
expect_contains "check -p satellite --features crate/feature: kept as it is" "$OUT" "\\ stylo/foo"
expect_not_contains "check -p satellite --features crate/feature: no satellite/ prefix" "$OUT" "satellite/stylo/foo"

# crown is a feature of satellite only, so with -p and no satellite
# --use-crown adds no feature, as mach did. It still compiles with crown.
OUT="$(SATELLITE_DRY_RUN=1 env -u CARGO_BUILD_RUSTC "$S/check.sh" --use-crown -p satellite-macros 2>/dev/null)"
expect_not_contains "check --use-crown -p: no crown feature for another crate" "$OUT" "--features"

dry "$S/test-unit.sh" -p satellite-macros --use-crown
expect_not_contains "test-unit --use-crown -p: no crown feature for another crate" "$OUT" "--features"

dry "$S/check.sh" --manifest-path /tmp/Cargo.toml
expect_count "check --manifest-path: only the caller's manifest" "$OUT" "--manifest-path" 1

dry "$S/check.sh" "a path/with spaces"
expect_contains "check: arguments with spaces stay one argument" "$OUT" 'a\ path/with\ spaces'

(cd /tmp && env -u CARGO_BUILD_RUSTC SATELLITE_DRY_RUN=1 "$S/check.sh") >"$ERR_FILE" 2>/dev/null
expect_contains "check: works from another directory" "$(cat "$ERR_FILE")" "$ROOT/src/servo/Cargo.toml"

(cd "$S/lib" && env -u CARGO_BUILD_RUSTC SATELLITE_DRY_RUN=1 ../check.sh) >"$ERR_FILE" 2>/dev/null
expect_contains "check: works through a relative path" "$(cat "$ERR_FILE")" "$ROOT/src/servo/Cargo.toml"

# rustup and cargo find rust-toolchain.toml and .cargo/config.toml from the
# working directory, so cargo runs from the repository root even when a script
# is called from somewhere else.
CWD_DIR="$(mktemp -d)"
TMP_DIRS+=("$CWD_DIR")
mkdir "$CWD_DIR/bin" "$CWD_DIR/elsewhere"
printf '#!/bin/sh\necho "$PWD $*" >>"%s"\n' "$CWD_DIR/log" >"$CWD_DIR/bin/cargo"
chmod +x "$CWD_DIR/bin/cargo"
for script in build check clippy doc; do
    (cd "$CWD_DIR/elsewhere" &&
        PATH="$CWD_DIR/bin:$PATH" CARGO_TARGET_DIR="$CWD_DIR/target" env -u SATELLITE_DRY_RUN -u CARGO_BUILD_RUSTC \
            "$S/$script.sh" >/dev/null 2>&1)
    expect_contains "$script: runs cargo from the repository root" "$(cat "$CWD_DIR/log" 2>/dev/null)" "$ROOT $script "
done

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

OUT="$(CARGO_BUILD_RUSTC=other SATELLITE_DRY_RUN=1 "$S/build.sh" --use-crown 2>"$ERR_FILE")"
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

# doc.sh copies the static files, including `.nojekyll`, which stops GitHub
# Pages from running Jekyll over the documentation.
DOC_BIN="$(mktemp -d)"
DOC_TARGET="$(mktemp -d)"
TMP_DIRS+=("$DOC_BIN" "$DOC_TARGET")
printf '#!/bin/sh\nexit 0\n' >"$DOC_BIN/cargo"
chmod +x "$DOC_BIN/cargo"
PATH="$DOC_BIN:$PATH" CARGO_TARGET_DIR="$DOC_TARGET" env -u SATELLITE_DRY_RUN "$S/doc.sh" >/dev/null 2>&1
if [[ -f "$DOC_TARGET/doc/.nojekyll" && -f "$DOC_TARGET/doc/index.html" ]]; then pass; else
    fail "doc: copies the static files, including .nojekyll" "found: $(ls -A "$DOC_TARGET/doc" 2>/dev/null | tr '\n' ' ')"
fi

dry "$S/clean.sh"
expect_contains "clean: runs cargo clean on the workspace" "$OUT" "cargo clean --manifest-path $ROOT/Cargo.toml"

# --- fmt.sh and lint.sh -----------------------------------------------------

RUSTFMT_ARGS='--config unstable_features=true --config binop_separator=Back --config imports_granularity=Module --config group_imports=StdExternalCrate'

dry "$S/fmt.sh"
expect_contains "fmt: formats Rust with the unstable options" "$OUT" "cargo fmt -- $RUSTFMT_ARGS"
expect_contains "fmt: formats TOML" "$OUT" "taplo fmt"
expect_not_contains "fmt: writes changes" "$OUT" "--check"
# `--all` would also format path dependencies, such as Satellite's other packages.
expect_not_contains "fmt: only formats workspace members" "$OUT" "--all"
expect_contains "fmt: formats the engine crates' TOML" "$OUT" 'src/\*/\*.toml'
expect_not_contains "fmt: no globs for the old components/ directory" "$OUT" "components/"

dry "$S/lint.sh"
expect_contains "lint: checks Rust formatting" "$OUT" "cargo fmt -- $RUSTFMT_ARGS --check"
expect_contains "lint: checks TOML formatting" "$OUT" "taplo fmt --check"
expect_not_contains "lint: only checks workspace members" "$OUT" "--all"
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
OUT="$(PATH="$FAKE_BIN:$PATH" env -u CARGO_BUILD_RUSTC -u SATELLITE_DRY_RUN "$S/lint.sh" 2>&1)"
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

dry "$S/test-unit.sh" -p satellite-macros
expect_contains "test-unit -p: runs nextest" "$OUT" "cargo nextest run"
expect_contains "test-unit -p: self-contained crate keeps its name" "$OUT" "-p satellite-macros "
expect_contains "test-unit -p: does not stop at the first failure" "$OUT" "--no-fail-fast"
expect_not_contains "test-unit -p: no _tests suffix" "$OUT" "satellite-macros_tests"
expect_not_contains "test-unit -p: no features" "$OUT" "--features"

dry "$S/test-unit.sh" -p script
expect_contains "test-unit -p: tests/unit crate gets the _tests suffix" "$OUT" "-p script_tests"

dry "$S/test-unit.sh" -p=script
expect_contains "test-unit -p=NAME: tests/unit crate gets the _tests suffix" "$OUT" "-p script_tests"

dry "$S/test-unit.sh" -pscript
expect_contains "test-unit -pNAME: tests/unit crate gets the _tests suffix" "$OUT" "-p script_tests"
expect_not_contains "test-unit -pNAME: only that package" "$OUT" "-p satellite "

dry "$S/test-unit.sh"
expect_contains "test-unit: includes the satellite crate" "$OUT" "-p satellite "
expect_contains "test-unit: includes self-contained crates" "$OUT" "-p selectors "
expect_contains "test-unit: includes tests/unit crates" "$OUT" "-p style_tests"
expect_contains "test-unit: the engine features, for satellite" "$OUT" "--features satellite/background_hang_monitor"

dry "$S/test-unit.sh" --doc -p satellite-macros
expect_contains "test-unit --doc: runs cargo test --doc" "$OUT" "cargo test --doc"
expect_not_contains "test-unit --doc: does not use nextest" "$OUT" "nextest"

dry "$S/test-unit.sh" --profile checked-release --nextest-profile ci
expect_contains "test-unit --profile: cargo profile for nextest" "$OUT" "--cargo-profile checked-release"
expect_contains "test-unit --nextest-profile: nextest profile" "$OUT" "--profile ci"

dry "$S/test-unit.sh" --profile checked-release --doc
expect_contains "test-unit --doc --profile: cargo profile" "$OUT" "--profile checked-release"

dry "$S/test-unit.sh" -r -p satellite-macros
expect_contains "test-unit -r: release profile" "$OUT" "--release"

dry "$S/test-unit.sh" -p satellite --features "foo bar"
expect_contains "test-unit --features: passes the caller's features" "$OUT" 'satellite/foo\ satellite/bar'

dry "$S/test-unit.sh" -p satellite --use-crown
expect_contains "test-unit --use-crown: adds the crown feature" "$OUT" "satellite/crown"

dry "$S/test-unit.sh" -p satellite-macros --features foo
expect_contains "test-unit -p without satellite: the caller's features" "$OUT" "--features foo"
expect_not_contains "test-unit -p without satellite: no engine features" "$OUT" "bluetooth"

dry "$S/test-unit.sh" --no-run
expect_not_contains "test-unit --no-run: no --no-fail-fast" "$OUT" "--no-fail-fast"

# --- bench.sh ---------------------------------------------------------------

dry "$S/bench.sh"
expect_contains "bench: runs cargo bench" "$OUT" "cargo bench --manifest-path"
expect_contains "bench: uses the satellite manifest" "$OUT" "$ROOT/src/servo/Cargo.toml"
expect_contains "bench: default features" "$OUT" "--features $DEFAULT_FEATURES"
expect_contains "bench: does not stop at the first failure" "$OUT" "--no-fail-fast"
expect_not_contains "bench: cargo's bench profile by default" "$OUT" "--profile"
expect_not_contains "bench: no --release, which cargo bench rejects" "$OUT" "--release"
expect_not_contains "bench: no Criterion arguments by default" "$OUT" " -- "
expect_contains "bench: only the bench targets" "$OUT" '--bench \* '

dry "$S/bench.sh" -r
expect_contains "bench -r: the release profile, by name" "$OUT" "--profile release"
expect_not_contains "bench -r: no --release" "$OUT" "--release"

dry "$S/bench.sh" -d
expect_not_contains "bench -d: still the bench profile" "$OUT" "--profile"

dry "$S/bench.sh" --profile production
expect_contains "bench --profile: the named profile" "$OUT" "--profile production"

dry "$S/bench.sh" --profile dev
expect_contains "bench --profile dev: kept, since it was asked for" "$OUT" "--profile dev"

dry "$S/bench.sh" --bench layout --save-baseline before
expect_contains "bench --bench: selects the target" "$OUT" "--bench layout"
expect_not_contains "bench --bench: no other bench targets" "$OUT" '--bench \*'
expect_ends_with "bench --save-baseline: goes to Criterion" "$OUT" "--no-fail-fast -- --save-baseline before "

dry "$S/bench.sh" --baseline=before --quick -- 'layout/'
expect_ends_with "bench --baseline=, --quick and a filter: go to Criterion in order" "$OUT" "-- --baseline=before --quick layout/ "

dry "$S/bench.sh" --list
expect_ends_with "bench --list: goes to Criterion" "$OUT" "-- --list "

dry "$S/bench.sh" --no-run --quick
expect_contains "bench --no-run: passed to cargo" "$OUT" "--no-run"
expect_not_contains "bench --no-run: no --no-fail-fast" "$OUT" "--no-fail-fast"
expect_not_contains "bench --no-run: no Criterion arguments" "$OUT" "--quick"

dry "$S/bench.sh" -p satellite-macros --quick
expect_contains "bench -p: passes the package" "$OUT" "-p satellite-macros"
expect_not_contains "bench -p without satellite: no engine features" "$OUT" "--features"
# The library's libtest harness rejects --quick, so only bench targets run.
expect_contains "bench -p --quick: only the bench targets" "$OUT" '--bench \* '
expect_ends_with "bench -p --quick: --quick goes to Criterion" "$OUT" "-- --quick "

for targets in --benches --lib --all-targets --bench=paint; do
    dry "$S/bench.sh" "$targets"
    expect_contains "bench $targets: passed to cargo" "$OUT" " $targets "
    expect_not_contains "bench $targets: the caller's targets only" "$OUT" '--bench \*'
done

dry "$S/bench.sh" --baseline
expect_status "bench --baseline without a name: fails" 1
expect_contains "bench --baseline without a name: says why" "$ERR" "needs a baseline name"

dry "$S/bench.sh" --save-baseline --quick
expect_status "bench --save-baseline followed by a flag: fails" 1
expect_contains "bench --save-baseline followed by a flag: says why" "$ERR" "needs a baseline name"

dry "$S/bench.sh" --help
expect_status "bench --help: exits 0" 0
expect_contains "bench --help: prints usage" "$OUT" "Usage: scripts/bench.sh"
expect_not_contains "bench --help: does not run cargo" "$OUT" "--manifest-path"

# --- page-errors.sh ---------------------------------------------------------

dry "$S/page-errors.sh" https://example.com/
expect_contains "page-errors: runs the example" "$OUT" "cargo run --manifest-path"
expect_contains "page-errors: uses the satellite manifest" "$OUT" "$ROOT/src/servo/Cargo.toml"
expect_contains "page-errors: default features" "$OUT" "--features $DEFAULT_FEATURES"
expect_ends_with "page-errors: the URL goes to the harness" "$OUT" "--example page_errors -- https://example.com/ "

dry "$S/page-errors.sh" -r --engine spidermonkey --wait=5 --cookies /tmp/c.txt --json --all-messages \
    --user-agent "A B" --timeout 60 --screenshot out.png https://example.com/
expect_contains "page-errors -r: the release profile" "$OUT" "--release"
expect_ends_with "page-errors: harness options go to the harness, in order" "$OUT" \
    '-- --engine spidermonkey --wait=5 --cookies /tmp/c.txt --json --all-messages --user-agent A\ B --timeout 60 --screenshot out.png https://example.com/ '

dry "$S/page-errors.sh" --locked https://example.com/
expect_contains "page-errors: other flags go to cargo" "$OUT" "--locked --example page_errors"

dry "$S/page-errors.sh" -- --help
expect_ends_with "page-errors: arguments after -- go to the harness" "$OUT" "page_errors -- --help "

dry "$S/page-errors.sh" --engine
expect_status "page-errors --engine without a value: fails" 1
expect_contains "page-errors --engine without a value: says why" "$ERR" "--engine needs a value"

dry "$S/page-errors.sh" --help
expect_status "page-errors --help: exits 0" 0
expect_contains "page-errors --help: prints usage" "$OUT" "Usage: scripts/page-errors.sh"
expect_not_contains "page-errors --help: does not run cargo" "$OUT" "--manifest-path"

# --- bootstrap.sh -----------------------------------------------------------

# Makes a directory to use as the whole PATH, so that the tests decide which
# package managers and tools bootstrap.sh can find. Arguments are the names of
# fake commands to add; they all succeed and print nothing.
make_path() {
    local dir tool
    dir="$(mktemp -d)"
    TMP_DIRS+=("$dir")
    for tool in bash dirname basename grep sed cat tr id mktemp rm; do
        ln -s "$(command -v "$tool")" "$dir/$tool"
    done
    printf '#!/bin/sh\necho Linux\n' >"$dir/uname"
    chmod +x "$dir/uname"
    for tool in "$@"; do
        printf '#!/bin/sh\nexit 0\n' >"$dir/$tool"
        chmod +x "$dir/$tool"
    done
    echo "$dir"
}

# bootstrap PATH_DIR [ARGS...] runs bootstrap.sh in dry-run mode with that PATH
# and no terminal on stdin.
bootstrap() {
    local path="$1"
    shift
    OUT="$(PATH="$path" SATELLITE_DRY_RUN=1 "$path/bash" "$S/bootstrap.sh" "$@" 2>"$ERR_FILE" </dev/null)"
    STATUS=$?
    ERR="$(cat "$ERR_FILE")"
}

bootstrap "$(make_path apt-get apt-cache sudo cargo python3)" --yes
expect_status "bootstrap apt: succeeds" 0
expect_contains "bootstrap apt: installs with apt-get" "$OUT" "sudo apt-get install -y --no-install-recommends"
expect_contains "bootstrap apt: installs the listed packages" "$OUT" "build-essential"
expect_contains "bootstrap apt: installs python3" "$OUT" " python3"
expect_not_contains "bootstrap apt: no WPT-only packages" "$OUT" "fonts-lato"

bootstrap "$(make_path dnf sudo cargo python3)" --yes
expect_contains "bootstrap dnf: installs with dnf" "$OUT" "sudo dnf install -y"
expect_contains "bootstrap dnf: installs the listed packages" "$OUT" "gstreamer1-devel"

bootstrap "$(make_path pacman sudo cargo python3)" --yes
expect_contains "bootstrap pacman: installs with pacman" "$OUT" "sudo pacman -S --needed --noconfirm"
expect_contains "bootstrap pacman: installs the listed packages" "$OUT" "base-devel"

bootstrap "$(make_path xbps-install sudo cargo python3)" --yes
expect_contains "bootstrap xbps: installs with xbps-install" "$OUT" "sudo xbps-install -y"

bootstrap "$(make_path cargo python3)" --yes
expect_status "bootstrap: unsupported system fails" 1
expect_contains "bootstrap: unsupported system says so" "$ERR" "Unsupported system"
expect_contains "bootstrap: unsupported system lists the packages" "$ERR" "build-essential"

# fake_apt_get DIR writes a fake apt-get that answers simulated installs (-s)
# with apt's own messages: it fails each package named in FAKE_APT_MISSING
# with "has no installation candidate", in FAKE_APT_UNKNOWN with "Unable to
# locate package", in FAKE_APT_BROKEN with a dependency error, and everything
# when FAKE_APT_ALL is set to an error message.
fake_apt_get() {
    cat >"$1/apt-get" <<'SH'
#!/bin/sh
if [ "$1 $2" = "install -s" ]; then
    eval "package=\${$#}"
    if [ -n "$FAKE_APT_ALL" ]; then echo "E: $FAKE_APT_ALL" >&2; exit 100; fi
    for p in $FAKE_APT_MISSING; do [ "$p" = "$package" ] && { echo "E: Package '$p' has no installation candidate" >&2; exit 100; }; done
    for p in $FAKE_APT_UNKNOWN; do [ "$p" = "$package" ] && { echo "E: Unable to locate package $p" >&2; exit 100; }; done
    for p in $FAKE_APT_BROKEN; do [ "$p" = "$package" ] && { echo "E: Unable to correct problems, you have held broken packages." >&2; exit 100; }; done
fi
exit 0
SH
    chmod +x "$1/apt-get"
}

# Packages that apt can't install on this release are left out: one that
# other packages still mention but nothing provides any more (Ubuntu 26.04
# replaced libgstreamer-plugins-good1.0-dev this way), and one that the
# release never had (libgstreamer-plugins-extra1.0-dev before 26.04). A
# package whose simulated install fails for another reason, such as a
# dependency problem, is kept, so that the real install reports apt's error
# instead of bootstrap silently leaving it out.
APT_PATH="$(make_path sudo cargo python3)"
fake_apt_get "$APT_PATH"
FAKE_APT_MISSING=libgstreamer-plugins-good1.0-dev FAKE_APT_UNKNOWN=libgstreamer-plugins-extra1.0-dev \
    FAKE_APT_BROKEN=libgstreamer-plugins-bad1.0-dev bootstrap "$APT_PATH" --yes
expect_status "bootstrap apt: succeeds when some packages can't be installed" 0
expect_not_contains "bootstrap apt: leaves out a package with no candidate" "$OUT" "libgstreamer-plugins-good1.0-dev"
expect_contains "bootstrap apt: says which package it skipped" "$ERR" "Skipping libgstreamer-plugins-good1.0-dev"
expect_not_contains "bootstrap apt: leaves out a package the release doesn't have" "$OUT" "libgstreamer-plugins-extra1.0-dev"
expect_contains "bootstrap apt: keeps a package with a dependency problem" "$OUT" "libgstreamer-plugins-bad1.0-dev"
expect_not_contains "bootstrap apt: doesn't call a dependency problem a missing package" "$ERR" "Skipping libgstreamer-plugins-bad1.0-dev"
expect_contains "bootstrap apt: keeps the packages apt can install" "$OUT" "libfreetype6-dev"

# On a system with a broken package, every simulated install fails. Nothing is
# skipped then, so that apt's own error, with its --fix-broken hint, is shown.
FAKE_APT_ALL="Unmet dependencies. Try 'apt --fix-broken install' with no packages (or specify a solution)." \
    bootstrap "$APT_PATH" --yes
expect_status "bootstrap apt: a broken system reaches apt's own error" 0
expect_not_contains "bootstrap apt: a broken system skips nothing" "$ERR" "Skipping"
expect_contains "bootstrap apt: a broken system still installs the list" "$OUT" "build-essential"

# When apt can install none of the packages, its package lists are probably
# missing, so the error says to run apt-get update.
FAKE_APT_ALL="Unable to locate package" bootstrap "$APT_PATH" --yes
expect_status "bootstrap apt: fails when apt can install none of the packages" 1
expect_contains "bootstrap apt: suggests apt-get update" "$ERR" "apt-get update"

bootstrap "$(make_path apt-get apt-cache sudo cargo python3)"
expect_status "bootstrap: needs --yes without a terminal" 1
expect_contains "bootstrap: names the --yes flag" "$ERR" "--yes"
expect_not_contains "bootstrap: installs nothing unconfirmed" "$OUT" "sudo"

bootstrap "$(make_path apt-get apt-cache sudo cargo python3)" --yes --skip-platform --skip-lints --skip-nextest
expect_status "bootstrap --skip-*: succeeds" 0
expect_not_contains "bootstrap --skip-platform: no system packages" "$OUT" "sudo"
expect_not_contains "bootstrap --skip-lints: no taplo" "$OUT" "taplo"
expect_not_contains "bootstrap --skip-lints: no crown" "$OUT" "crown"
expect_not_contains "bootstrap --skip-nextest: no nextest" "$OUT" "nextest"

bootstrap "$(make_path apt-get apt-cache sudo cargo python3)" --yes --skip-platform
expect_contains "bootstrap: installs cargo-binstall" "$OUT" "cargo install --locked cargo-binstall@1.27.0"
expect_contains "bootstrap: installs the pinned nextest" "$OUT" "cargo binstall --no-confirm cargo-nextest@0.9.140"
expect_contains "bootstrap: installs taplo" "$OUT" "cargo binstall --no-confirm taplo-cli"
expect_contains "bootstrap: installs crown" "$OUT" "cargo install --path $ROOT/support/crown"

bootstrap "$(make_path apt-get apt-cache sudo cargo python3 cargo-binstall cargo-nextest taplo)" --yes --skip-platform
expect_not_contains "bootstrap: keeps an installed cargo-binstall" "$OUT" "cargo-binstall@"
expect_not_contains "bootstrap: keeps an installed nextest" "$OUT" "cargo-nextest"
expect_not_contains "bootstrap: keeps an installed taplo" "$OUT" "taplo-cli"

# On macOS, GStreamer comes from the official packages, which need sudo.
MAC_PATH="$(make_path brew sudo curl installer cargo python3)"
printf '#!/bin/sh\necho Darwin\n' >"$MAC_PATH/uname"
bootstrap "$MAC_PATH" --yes
expect_status "bootstrap macOS: succeeds" 0
expect_contains "bootstrap macOS: installs the Brewfile" "$OUT" "brew bundle install --file"
expect_contains "bootstrap macOS: downloads GStreamer" "$OUT" "gstreamer-1.0-1.22.3-universal.pkg"
expect_contains "bootstrap macOS: downloads the GStreamer development files" "$OUT" "gstreamer-1.0-devel-1.22.3-universal.pkg"
expect_count "bootstrap macOS: installs both packages" "$OUT" "sudo installer -pkg" 2

bootstrap "$MAC_PATH"
expect_status "bootstrap macOS: without --yes, skips GStreamer but succeeds" 0
expect_not_contains "bootstrap macOS: without --yes, nothing runs as root" "$OUT" "sudo"
expect_contains "bootstrap macOS: without --yes, says GStreamer was skipped" "$ERR" "GStreamer was not installed"

# crown is installed from the repository root, so that it is built with the
# pinned toolchain, which has rustc-dev.
CROWN_PATH="$(make_path python3)"
printf '#!/bin/sh\necho "$PWD $*" >>"%s"\n' "$CROWN_PATH/log" >"$CROWN_PATH/cargo"
chmod +x "$CROWN_PATH/cargo"
(cd "$CROWN_PATH" && env -u SATELLITE_DRY_RUN PATH="$CROWN_PATH" "$CROWN_PATH/bash" "$S/bootstrap.sh" --yes --skip-platform --skip-nextest </dev/null >/dev/null 2>&1)
expect_contains "bootstrap: installs crown from the repository root" "$(cat "$CROWN_PATH/log" 2>/dev/null)" "$ROOT install --path $ROOT/support/crown"

bootstrap "$(make_path apt-get apt-cache sudo cargo)" --yes --skip-platform
expect_status "bootstrap: fails without Python" 1
expect_contains "bootstrap: explains why Python is needed" "$ERR" "required at build time"

# old_python DIR NAME adds a fake Python 3.9 to DIR: it runs, but fails the
# version test, which bootstrap.sh runs with -c.
old_python() {
    printf '#!/bin/sh\nif [ "$1" = -c ]; then exit 1; fi\necho Python 3.9.6\n' >"$1/$2"
    chmod +x "$1/$2"
}

OLD_PATH="$(make_path apt-get apt-cache sudo cargo)"
old_python "$OLD_PATH" python3
bootstrap "$OLD_PATH" --yes --skip-platform
expect_status "bootstrap: fails with Python older than 3.10" 1
expect_contains "bootstrap: says which Python is too old" "$ERR" "Python 3.9.6"
expect_contains "bootstrap: asks for Python 3.10 or newer" "$ERR" "3.10 or newer"
expect_not_contains "bootstrap: checks Python before installing the tools" "$OUT" "cargo install"

PY_DIR="$(make_path)"
printf '#!/bin/sh\nexit 0\n' >"$PY_DIR/my-python"
chmod +x "$PY_DIR/my-python"
OLD_PATH="$(make_path apt-get apt-cache sudo cargo)"
old_python "$OLD_PATH" python3
PYTHON3="$PY_DIR/my-python" bootstrap "$OLD_PATH" --yes --skip-platform
expect_status "bootstrap: uses the Python that PYTHON3 names" 0

# --- fuzz.sh ----------------------------------------------------------------

FUZZ="$ROOT/fuzz"

dry "$S/fuzz.sh" list
expect_status "fuzz list: succeeds" 0
expect_contains "fuzz list: lists the url target" "$OUT" "url_parse"
expect_contains "fuzz list: lists the webvtt target" "$OUT" "webvtt_parse"
expect_contains "fuzz list: lists the xpath target" "$OUT" "xpath_parse"

dry "$S/fuzz.sh" run url_parse
expect_status "fuzz run: succeeds" 0
expect_contains "fuzz run: runs cargo-fuzz on nightly" "$OUT" "cargo +nightly fuzz run --fuzz-dir $FUZZ"
expect_contains "fuzz run: AddressSanitizer by default" "$OUT" "--sanitizer address"
expect_contains "fuzz run: debug assertions by default" "$OUT" "--debug-assertions"
# A cargo-fuzz built for musl (cargo-binstall's) defaults to the musl target,
# which links libc statically, and the sanitizers refuse that.
FUZZ_HOST="$(rustc -vV | sed -n 's/^host: //p')"
expect_contains "fuzz run: builds for the host target" "$OUT" "--target $FUZZ_HOST"
expect_contains "fuzz run: writes to the corpus, reads the seeds" "$OUT" "url_parse $FUZZ/corpus/url_parse $FUZZ/seeds/url_parse --"
expect_contains "fuzz run: default libFuzzer flags" "$OUT" "-- -timeout=10 -rss_limit_mb=4096 -malloc_limit_mb=4096"
expect_contains "fuzz run: the target's dictionary" "$OUT" "-dict=$FUZZ/dictionaries/url_parse.dict"
expect_contains "fuzz run: the target's options file" "$OUT" "-max_len=2048"
expect_not_contains "fuzz run: no time limit by default" "$OUT" "-max_total_time"
expect_not_contains "fuzz run: no comments from the options file" "$OUT" "#"

dry "$S/fuzz.sh" run url_parse --time 30 -j 4 -- -max_len=10 -runs=5
expect_contains "fuzz run --time: sets the time limit" "$OUT" "-max_total_time=30"
expect_contains "fuzz run -j: passes the jobs" "$OUT" "--jobs 4 url_parse"
expect_ends_with "fuzz run --: the caller's flags come last" "$OUT" "-max_len=2048 -max_total_time=30 -max_len=10 -runs=5 "

dry "$S/fuzz.sh" run url_parse --sanitizer none --no-debug-assertions
expect_contains "fuzz run --sanitizer: passes the sanitizer" "$OUT" "--sanitizer none"
expect_contains "fuzz run --no-debug-assertions: asks for --release" "$OUT" "--sanitizer none --release url_parse"
expect_not_contains "fuzz run --no-debug-assertions: no debug assertions" "$OUT" "--debug-assertions"

SATELLITE_FUZZ_TOOLCHAIN=nightly-2026-01-01 dry "$S/fuzz.sh" build
expect_contains "fuzz SATELLITE_FUZZ_TOOLCHAIN: picks the toolchain" "$OUT" "cargo +nightly-2026-01-01 fuzz build"
expect_count "fuzz build: builds every target at once" "$OUT" "fuzz build" 1

dry "$S/fuzz.sh" build url_parse xpath_parse
expect_count "fuzz build TARGET...: builds each named target" "$OUT" "fuzz build" 2

dry "$S/fuzz.sh" smoke
expect_status "fuzz smoke: succeeds" 0
expect_count "fuzz smoke: runs every target" "$OUT" "fuzz run" 3
expect_count "fuzz smoke: 60 seconds each by default" "$OUT" "-max_total_time=60" 3

dry "$S/fuzz.sh" smoke --time=5 webvtt_parse
expect_count "fuzz smoke TARGET: runs only that target" "$OUT" "fuzz run" 1
expect_contains "fuzz smoke --time: sets the time" "$OUT" "-max_total_time=5"

dry "$S/fuzz.sh" cmin xpath_parse
expect_contains "fuzz cmin: minimizes the corpus" "$OUT" "fuzz cmin --fuzz-dir $FUZZ --target $FUZZ_HOST --sanitizer address --debug-assertions xpath_parse $FUZZ/corpus/xpath_parse --"
expect_not_contains "fuzz cmin: leaves the seeds alone" "$OUT" "seeds"

dry "$S/fuzz.sh" tmin url_parse /tmp/crash
expect_ends_with "fuzz tmin: passes the input" "$OUT" "url_parse /tmp/crash "

dry "$S/fuzz.sh" coverage url_parse
expect_contains "fuzz coverage: covers the corpus and seeds" "$OUT" "url_parse $FUZZ/corpus/url_parse $FUZZ/seeds/url_parse"
expect_not_contains "fuzz coverage: no sanitizer" "$OUT" "--sanitizer"

dry "$S/fuzz.sh" run nope
expect_status "fuzz run: fails for an unknown target" 1
expect_contains "fuzz run: names the unknown target" "$ERR" "no fuzz target named \`nope\`"

dry "$S/fuzz.sh" run
expect_status "fuzz run: needs a target" 1

dry "$S/fuzz.sh" tmin url_parse
expect_status "fuzz tmin: needs an input" 1

dry "$S/fuzz.sh" run url_parse --time soon
expect_status "fuzz --time: needs a number" 1

dry "$S/fuzz.sh" run url_parse -s bogus
expect_status "fuzz --sanitizer: rejects an unknown sanitizer" 1

dry "$S/fuzz.sh" run url_parse --frob
expect_status "fuzz: rejects an unknown option" 1
expect_contains "fuzz: says libFuzzer flags go after --" "$ERR" "after --"

dry "$S/fuzz.sh" frob
expect_status "fuzz: rejects an unknown command" 1

dry "$S/fuzz.sh"
expect_status "fuzz: fails without a command" 1
expect_contains "fuzz: prints the usage without a command" "$ERR" "Usage: scripts/fuzz.sh"

dry "$S/fuzz.sh" --help
expect_status "fuzz --help: succeeds" 0
expect_contains "fuzz --help: lists the commands" "$OUT" "smoke [TARGET...]"

FUZZ_PATH="$(make_path cargo)"
OUT="$(env -u SATELLITE_DRY_RUN PATH="$FUZZ_PATH" "$FUZZ_PATH/bash" "$S/fuzz.sh" build 2>&1)"
STATUS=$?
expect_status "fuzz: fails without cargo-fuzz" 1
expect_contains "fuzz: says how to install cargo-fuzz" "$OUT" "cargo +nightly install cargo-fuzz"

# Every fuzz target has a dictionary, an options file and seeds.
for file in "$FUZZ"/fuzz_targets/*.rs; do
    target="$(basename "$file" .rs)"
    if [[ -f "$FUZZ/dictionaries/$target.dict" ]]; then pass; else fail "fuzz: $target has a dictionary"; fi
    if [[ -f "$FUZZ/options/$target.options" ]]; then pass; else fail "fuzz: $target has an options file"; fi
    if compgen -G "$FUZZ/seeds/$target/*" >/dev/null; then pass; else fail "fuzz: $target has seeds"; fi
    expect_contains "fuzz: $target is a [[bin]] in fuzz/Cargo.toml" "$(cat "$FUZZ/Cargo.toml")" "name = \"$target\""
done

printf '%s passed, %s failed\n' "$PASSED" "$FAILED"
[[ "$FAILED" == 0 ]]
