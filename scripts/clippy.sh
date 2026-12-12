#!/usr/bin/env bash
# Copyright (c) 2026 Joseph Quinn
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Runs clippy on the `satellite` crate. Warnings are errors.

set -euo pipefail

# shellcheck source=scripts/lib/env.sh
source "$(dirname "${BASH_SOURCE[0]}")/lib/env.sh"

USAGE="Usage: scripts/clippy.sh [options] [cargo arguments] [-- clippy arguments]

Lint the satellite crate with \`cargo clippy\`. Warnings are always denied."

# TODO(47512): Move the first two to `workspace.lints.clippy` once every
# `Cargo.toml` specifies `lints.workspace = true`.
LINT_FLAGS=(--deny=clippy::disallowed_types --warn=clippy::redundant-clone -D warnings)

satellite_parse_args "$@"
satellite_setup_env

# The lint flags go after `--`. If the caller already gave one, their flags
# stay first and ours are added after them.
has_separator=0
for arg in ${SATELLITE_CARGO_ARGS[@]+"${SATELLITE_CARGO_ARGS[@]}"}; do
    if [[ "$arg" == "--" ]]; then
        has_separator=1
        break
    fi
done

if ((has_separator == 1)); then
    satellite_cargo clippy "${LINT_FLAGS[@]}"
else
    satellite_cargo clippy -- "${LINT_FLAGS[@]}"
fi
