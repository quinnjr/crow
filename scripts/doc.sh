#!/usr/bin/env bash
# Copyright (c) 2026 Joseph Quinn
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Builds the API documentation for the `satellite` crate and its dependencies.

set -euo pipefail

# shellcheck source=scripts/lib/env.sh
source "$(dirname "${BASH_SOURCE[0]}")/lib/env.sh"

USAGE="Usage: scripts/doc.sh [options] [cargo arguments]

Build the API documentation with \`cargo doc\` into target/doc."

satellite_parse_args "$@"
satellite_setup_env

# Documentation errors in one crate shouldn't stop the others from being
# documented, at the cost of hiding documentation problems.
RUSTC=rustc satellite_cargo doc --lib --keep-going

if [[ "${SATELLITE_DRY_RUN:-0}" != "1" ]]; then
    docs="${CARGO_TARGET_DIR:-$SATELLITE_ROOT/target}/doc"
    mkdir -p "$docs"
    # Copy the directory's contents, including `.nojekyll`, which a `*` glob
    # would miss.
    cp -R "$SATELLITE_ROOT/etc/doc.servo.org/." "$docs/"
fi
