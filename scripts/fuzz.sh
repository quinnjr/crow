#!/usr/bin/env bash
# Copyright (c) 2026 Joseph Quinn
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Builds and runs the fuzz targets in `fuzz/` with cargo-fuzz and libFuzzer.

set -euo pipefail

# shellcheck source=scripts/lib/env.sh
source "$(dirname "${BASH_SOURCE[0]}")/lib/env.sh"

# The libFuzzer flags every target gets. A test input that runs for more than
# 10 seconds or takes more than 4 GiB is reported as a bug: web content must
# not be able to hang the engine or exhaust its memory.
SATELLITE_FUZZ_DEFAULT_FLAGS=(
    -timeout=10
    -rss_limit_mb=4096
    -malloc_limit_mb=4096
    -print_final_stats=1
)

USAGE="Usage: scripts/fuzz.sh COMMAND [options] [TARGET...] [-- libFuzzer flags]

Commands:
  list                 List the fuzz targets
  build [TARGET...]    Build the targets, all of them by default
  run TARGET           Fuzz TARGET until it finds a crash or is stopped
  smoke [TARGET...]    Fuzz each target for a short time (60 seconds unless
                       --time is given), all of them by default
  cmin TARGET          Minimize the corpus of TARGET
  tmin TARGET FILE     Minimize an input that makes TARGET crash
  coverage TARGET      Collect coverage of TARGET's corpus and seeds

Options:
      --time SECONDS        Stop fuzzing each target after SECONDS
  -j, --jobs N              Fuzz with N processes (run)
  -s, --sanitizer NAME      address (the default), leak, memory, thread or none
      --no-debug-assertions Build without debug assertions and overflow checks
  -h, --help                Show this help

Flags after -- go to libFuzzer, after the defaults, so they win. The defaults
are ${SATELLITE_FUZZ_DEFAULT_FLAGS[*]},
then the target's dictionary in fuzz/dictionaries and its flags in fuzz/options.

New inputs go to fuzz/corpus/TARGET, and crashes to fuzz/artifacts/TARGET. The
seeds in fuzz/seeds/TARGET are read but never changed.

cargo-fuzz needs a nightly toolchain: set SATELLITE_FUZZ_TOOLCHAIN to use another
one than \`nightly\`. Install it with \`cargo +nightly install cargo-fuzz\`. Set
SATELLITE_DRY_RUN=1 to print the commands instead of running them."

FUZZ_DIR="$SATELLITE_ROOT/fuzz"
TOOLCHAIN="${SATELLITE_FUZZ_TOOLCHAIN:-nightly}"
SMOKE_SECONDS=60

COMMAND=""
TIME=""
SANITIZER=address
DEBUG_ASSERTIONS=1
JOBS_ARGS=()
POSITIONAL=()
FUZZER_FLAGS=()
# Filled by the functions below, which can't return arrays.
TARGETS=()
FLAGS=()
DIRS=()

# find_targets fills TARGETS with every fuzz target, or the ones named on the
# command line.
find_targets() {
    local file target
    TARGETS=()
    if ((${#POSITIONAL[@]} > 0)); then
        for target in "${POSITIONAL[@]}"; do
            check_target "$target"
            TARGETS+=("$target")
        done
        return
    fi
    for file in "$FUZZ_DIR"/fuzz_targets/*.rs; do
        [[ -e "$file" ]] || continue
        file="${file##*/}"
        TARGETS+=("${file%.rs}")
    done
}

check_target() {
    [[ -f "$FUZZ_DIR/fuzz_targets/$1.rs" ]] ||
        satellite_die "no fuzz target named \`$1\`. Run \`scripts/fuzz.sh list\` to see them."
}

# target_flags TARGET fills FLAGS with the libFuzzer flags for TARGET: the
# defaults, its dictionary, the flags in its options file, the time limit,
# and last the flags given after --.
target_flags() {
    local line
    FLAGS=("${SATELLITE_FUZZ_DEFAULT_FLAGS[@]}")
    if [[ -f "$FUZZ_DIR/dictionaries/$1.dict" ]]; then
        FLAGS+=("-dict=$FUZZ_DIR/dictionaries/$1.dict")
    fi
    if [[ -f "$FUZZ_DIR/options/$1.options" ]]; then
        while IFS= read -r line || [[ -n "$line" ]]; do
            line="${line#"${line%%[![:space:]]*}"}"
            line="${line%"${line##*[![:space:]]}"}"
            [[ -z "$line" || "$line" == \#* ]] && continue
            FLAGS+=("$line")
        done <"$FUZZ_DIR/options/$1.options"
    fi
    if [[ -n "$TIME" ]]; then
        FLAGS+=("-max_total_time=$TIME")
    fi
    if ((${#FUZZER_FLAGS[@]} > 0)); then
        FLAGS+=("${FUZZER_FLAGS[@]}")
    fi
}

# corpus_dirs TARGET fills DIRS with the corpus directories for TARGET. The one
# that libFuzzer writes new inputs to comes first; the seeds are only read.
corpus_dirs() {
    DIRS=("$FUZZ_DIR/corpus/$1")
    if [[ -d "$FUZZ_DIR/seeds/$1" ]]; then
        DIRS+=("$FUZZ_DIR/seeds/$1")
    fi
}

# cargo_fuzz SUBCOMMAND ARGS... runs cargo-fuzz with the build options.
cargo_fuzz() {
    local subcommand="$1"
    shift
    # cargo-fuzz builds for the target it was itself built for, unless told.
    # A musl build of it (cargo-binstall's) would build the targets for musl,
    # which links libc statically, and the sanitizers refuse that.
    local host
    host="$(rustc -vV | sed -n 's/^host: //p')"
    local command=(cargo "+$TOOLCHAIN" fuzz "$subcommand" --fuzz-dir "$FUZZ_DIR" --target "$host")
    # Coverage builds use their own instrumentation, not a sanitizer.
    if [[ "$subcommand" != "coverage" ]]; then
        command+=(--sanitizer "$SANITIZER")
    fi
    # cargo-fuzz builds with optimizations either way. --release is how it is
    # told to leave out the debug assertions and overflow checks.
    if ((DEBUG_ASSERTIONS == 1)); then
        command+=(--debug-assertions)
    else
        command+=(--release)
    fi
    satellite_run "${command[@]}" "$@"
}

# fuzz TARGET runs libFuzzer on TARGET with its corpus, seeds and flags.
fuzz() {
    corpus_dirs "$1"
    target_flags "$1"
    if [[ "${SATELLITE_DRY_RUN:-0}" != "1" ]]; then
        mkdir -p "${DIRS[0]}"
    fi
    if ((${#JOBS_ARGS[@]} > 0)); then
        cargo_fuzz run "${JOBS_ARGS[@]}" "$1" "${DIRS[@]}" -- "${FLAGS[@]}"
    else
        cargo_fuzz run "$1" "${DIRS[@]}" -- "${FLAGS[@]}"
    fi
}

# needs_args COUNT WHAT stops unless exactly COUNT arguments follow the
# command, and checks that the first one names a target.
needs_args() {
    ((${#POSITIONAL[@]} == $1)) || satellite_die "$COMMAND needs $2. Run \`scripts/fuzz.sh --help\`."
    check_target "${POSITIONAL[0]}"
}

while (($# > 0)); do
    case "$1" in
        -h | --help)
            printf '%s\n' "$USAGE"
            exit 0
            ;;
        --time)
            (($# >= 2)) || satellite_die "--time needs a number of seconds"
            TIME="$2"
            shift
            ;;
        --time=*) TIME="${1#--time=}" ;;
        -j | --jobs)
            (($# >= 2)) || satellite_die "$1 needs a number of processes"
            JOBS_ARGS=(--jobs "$2")
            shift
            ;;
        --jobs=*) JOBS_ARGS=(--jobs "${1#--jobs=}") ;;
        -s | --sanitizer)
            (($# >= 2)) || satellite_die "$1 needs a sanitizer name"
            SANITIZER="$2"
            shift
            ;;
        --sanitizer=*) SANITIZER="${1#--sanitizer=}" ;;
        --no-debug-assertions) DEBUG_ASSERTIONS=0 ;;
        --)
            shift
            FUZZER_FLAGS=("$@")
            break
            ;;
        -*) satellite_die "unknown option \`$1\`. Pass libFuzzer flags after --." ;;
        *)
            if [[ -z "$COMMAND" ]]; then
                COMMAND="$1"
            else
                POSITIONAL+=("$1")
            fi
            ;;
    esac
    shift
done

if [[ -n "$TIME" && ! "$TIME" =~ ^[0-9]+$ ]]; then
    satellite_die "--time needs a whole number of seconds, not \`$TIME\`"
fi
case "$SANITIZER" in
    address | leak | memory | thread | none) ;;
    *) satellite_die "unknown sanitizer \`$SANITIZER\`: use address, leak, memory, thread or none" ;;
esac

case "$COMMAND" in
    list | "") ;;
    *)
        if [[ "${SATELLITE_DRY_RUN:-0}" != "1" ]] && ! command -v cargo-fuzz >/dev/null 2>&1; then
            satellite_die "cargo-fuzz not found. Install it with \`cargo +$TOOLCHAIN install cargo-fuzz --locked\`."
        fi
        ;;
esac

# Leak reports go through the same suppressions as for the unit tests.
satellite_setup_env

case "$COMMAND" in
    list)
        find_targets
        printf '%s\n' "${TARGETS[@]}"
        ;;
    build)
        if ((${#POSITIONAL[@]} == 0)); then
            cargo_fuzz build
        else
            find_targets
            for target in "${TARGETS[@]}"; do
                cargo_fuzz build "$target"
            done
        fi
        ;;
    run)
        needs_args 1 "one target"
        fuzz "${POSITIONAL[0]}"
        ;;
    smoke)
        find_targets
        TIME="${TIME:-$SMOKE_SECONDS}"
        failed=()
        for target in "${TARGETS[@]}"; do
            printf '=== %s, for %s seconds\n' "$target" "$TIME" >&2
            fuzz "$target" || failed+=("$target")
        done
        if ((${#failed[@]} > 0)); then
            satellite_die "fuzzing found a problem in: ${failed[*]}. The inputs are in fuzz/artifacts."
        fi
        ;;
    cmin)
        needs_args 1 "one target"
        TIME=""
        target_flags "${POSITIONAL[0]}"
        cargo_fuzz cmin "${POSITIONAL[0]}" "$FUZZ_DIR/corpus/${POSITIONAL[0]}" -- "${FLAGS[@]}"
        ;;
    tmin)
        needs_args 2 "a target and an input file"
        if ((${#FUZZER_FLAGS[@]} > 0)); then
            cargo_fuzz tmin "${POSITIONAL[0]}" "${POSITIONAL[1]}" -- "${FUZZER_FLAGS[@]}"
        else
            cargo_fuzz tmin "${POSITIONAL[0]}" "${POSITIONAL[1]}"
        fi
        ;;
    coverage)
        needs_args 1 "one target"
        corpus_dirs "${POSITIONAL[0]}"
        if ((${#FUZZER_FLAGS[@]} > 0)); then
            cargo_fuzz coverage "${POSITIONAL[0]}" "${DIRS[@]}" -- "${FUZZER_FLAGS[@]}"
        else
            cargo_fuzz coverage "${POSITIONAL[0]}" "${DIRS[@]}"
        fi
        ;;
    "")
        printf '%s\n' "$USAGE" >&2
        exit 1
        ;;
    *)
        satellite_die "unknown command \`$COMMAND\`. Run \`scripts/fuzz.sh --help\`."
        ;;
esac
