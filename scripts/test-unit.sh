#!/usr/bin/env bash
# Copyright (c) 2026 Joseph Quinn
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Runs the Rust unit tests with cargo-nextest, or the doc tests with --doc.

set -euo pipefail

# shellcheck source=scripts/lib/env.sh
source "$(dirname "${BASH_SOURCE[0]}")/lib/env.sh"
# shellcheck source=scripts/lib/packages.sh
source "$(dirname "${BASH_SOURCE[0]}")/lib/packages.sh"

USAGE="Usage: scripts/test-unit.sh [options] [-p CRATE]... [cargo arguments]

Run the unit tests. Without -p, every crate in tests/unit and every crate
with its own tests is tested.

Options:
      --doc                   Run the doc tests with \`cargo test --doc\`
      --bench                 Run the benchmarks with \`cargo bench\`
      --nextest-profile NAME  Use the named nextest profile
      --nocapture             Show the output of passing tests"

is_self_contained() {
    local crate
    for crate in "${SATELLITE_SELF_CONTAINED_TESTS[@]}"; do
        [[ "$crate" == "$1" ]] && return 0
    done
    return 1
}

satellite_parse_args "$@"
satellite_setup_env

mode="nextest"
nextest_profile=""
nocapture=0
no_run=0
requested=()
rest=()

set -- ${SATELLITE_CARGO_ARGS[@]+"${SATELLITE_CARGO_ARGS[@]}"}
while (($# > 0)); do
    case "$1" in
        --doc) mode="doc" ;;
        --bench) mode="bench" ;;
        --nocapture) nocapture=1 ;;
        --nextest-profile)
            (($# >= 2)) || satellite_die "--nextest-profile needs a profile name"
            nextest_profile="$2"
            shift
            ;;
        --nextest-profile=*) nextest_profile="${1#--nextest-profile=}" ;;
        -p | --package)
            requested+=("$2")
            shift
            ;;
        --package=*) requested+=("${1#--package=}") ;;
        --no-run)
            no_run=1
            rest+=("$1")
            ;;
        --)
            rest+=("$@")
            break
            ;;
        *) rest+=("$1") ;;
    esac
    shift
done

# Work out the packages. A crate in tests/unit/<name> is called <name>_tests.
packages=()
if ((${#requested[@]} > 0)); then
    for crate in "${requested[@]}"; do
        if is_self_contained "$crate"; then
            packages+=(-p "$crate")
        else
            packages+=(-p "${crate%_tests}_tests")
        fi
    done
else
    for directory in "$SATELLITE_ROOT"/tests/unit/*/; do
        packages+=(-p "$(basename "$directory")_tests")
    done
    for crate in "${SATELLITE_SELF_CONTAINED_TESTS[@]}"; do
        packages+=(-p "$crate")
    done
fi

command=(cargo)
case "$mode" in
    nextest)
        command+=(nextest run)
        # nextest's own --profile selects a nextest profile, so the cargo
        # profile has a different name there.
        case "$SATELLITE_PROFILE_NAME" in
            dev) ;;
            release) command+=(--release) ;;
            *) command+=(--cargo-profile "$SATELLITE_PROFILE_NAME") ;;
        esac
        if [[ -n "$nextest_profile" ]]; then
            command+=(--profile "$nextest_profile")
        fi
        ;;
    doc) command+=(test --doc ${SATELLITE_PROFILE_ARGS[@]+"${SATELLITE_PROFILE_ARGS[@]}"}) ;;
    bench) command+=(bench ${SATELLITE_PROFILE_ARGS[@]+"${SATELLITE_PROFILE_ARGS[@]}"}) ;;
esac

command+=("${packages[@]}")
# Features can only be given for the `satellite` crate, as satellite/<feature>. When it is
# tested, it gets the engine features, as in a build. Otherwise only the
# caller's features are passed on.
if ((${#requested[@]} == 0)) || satellite_has_satellite "${requested[@]}"; then
    command+=(--features "${SATELLITE_ENGINE_FEATURES[*]/#/satellite/}")
elif ((${#SATELLITE_EXTRA_FEATURES[@]} > 0)); then
    command+=(--features "${SATELLITE_EXTRA_FEATURES[*]}")
fi
if ((no_run == 0)); then
    command+=(--no-fail-fast)
fi
if ((nocapture == 1)) && [[ "$mode" == "nextest" ]]; then
    command+=(--nocapture)
fi
command+=(${rest[@]+"${rest[@]}"})
if ((nocapture == 1)) && [[ "$mode" != "nextest" ]]; then
    command+=(-- --nocapture)
fi

cd "$SATELLITE_ROOT"
satellite_run "${command[@]}"
