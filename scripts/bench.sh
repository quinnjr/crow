#!/usr/bin/env bash
# Copyright (c) 2026 Joseph Quinn
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Runs the Criterion benchmarks of the `satellite` crate, or of the packages given
# with -p.

set -euo pipefail

# shellcheck source=scripts/lib/env.sh
source "$(dirname "${BASH_SOURCE[0]}")/lib/env.sh"

USAGE="Usage: scripts/bench.sh [options] [cargo arguments] [-- criterion arguments]

Run the Criterion benchmarks with \`cargo bench\`. Without -p, the benchmarks
of the satellite crate run: page_load, javascript, layout and paint. Only bench
targets run unless cargo arguments select others. The benchmarks use cargo's
bench profile unless -r or --profile is given. Here -d means the bench
profile too, not the dev profile. Reports go to target/criterion, with an HTML report at
target/criterion/report/index.html.

Options:
      --bench NAME          Run only the named benchmark target (repeatable)
      --save-baseline NAME  Save the results as a named baseline
      --baseline NAME       Compare with a saved baseline instead of the last run
      --quick               Run each benchmark for a short time, to check that
                            it works rather than to measure it
      --list                List the benchmarks instead of running them
      --no-run              Compile the benchmarks without running them.
                            Criterion arguments are then ignored

Arguments after -- go to Criterion. A bare word there is a regular expression
that selects benchmarks by name, as in \`scripts/bench.sh -- 'layout/'\`."

satellite_parse_args "$@"
satellite_setup_env

# `cargo bench` has no --release flag, so -r names the release profile.
# Without a profile, or with -d, cargo uses its bench profile: a dev build is
# not worth measuring. `--profile dev` still asks for one explicitly.
if [[ "$SATELLITE_PROFILE_NAME" == "release" ]]; then
    SATELLITE_PROFILE_ARGS=(--profile release)
fi

no_run=0
has_target=0
cargo_args=()
criterion_args=()

set -- ${SATELLITE_CARGO_ARGS[@]+"${SATELLITE_CARGO_ARGS[@]}"}
while (($# > 0)); do
    case "$1" in
        --save-baseline | --baseline)
            (($# >= 2)) && [[ "$2" != -* ]] || satellite_die "$1 needs a baseline name"
            criterion_args+=("$1" "$2")
            shift
            ;;
        --save-baseline=* | --baseline=*) criterion_args+=("$1") ;;
        --quick | --list) criterion_args+=("$1") ;;
        --no-run)
            no_run=1
            cargo_args+=("$1")
            ;;
        --)
            shift
            criterion_args+=("$@")
            break
            ;;
        --lib | --bins | --bin | --bin=* | --examples | --example | --example=* | \
            --tests | --test | --test=* | --benches | --bench | --bench=* | --all-targets | --doc)
            has_target=1
            cargo_args+=("$1")
            ;;
        *) cargo_args+=("$1") ;;
    esac
    shift
done

# Unless the caller picked targets, run only the bench targets. A library's
# libtest harness would also run otherwise, and it rejects Criterion's flags.
if ((has_target == 0)); then
    cargo_args+=(--bench '*')
fi

SATELLITE_CARGO_ARGS=(${cargo_args[@]+"${cargo_args[@]}"})
extra=()
if ((no_run == 0)); then
    extra+=(--no-fail-fast)
    if ((${#criterion_args[@]} > 0)); then
        extra+=(-- "${criterion_args[@]}")
    fi
fi
satellite_cargo bench ${extra[@]+"${extra[@]}"}
