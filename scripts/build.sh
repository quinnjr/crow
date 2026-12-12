#!/usr/bin/env bash
# Copyright (c) 2026 Joseph Quinn
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Builds the `satellite` library.

set -euo pipefail

# shellcheck source=scripts/lib/env.sh
source "$(dirname "${BASH_SOURCE[0]}")/lib/env.sh"

USAGE="Usage: scripts/build.sh [options] [cargo arguments]

Build the satellite library with \`cargo build\`. Cargo's build timings are written
to target/cargo-timings."

satellite_parse_args "$@"
satellite_setup_env

if ((SATELLITE_USE_CROWN == 1)); then
    echo "Building $SATELLITE_PROFILE_NAME build with crown enabled." >&2
else
    echo "Building $SATELLITE_PROFILE_NAME build with crown disabled (no JS garbage collection linting)." >&2
fi

satellite_cargo build --timings
