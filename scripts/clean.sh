#!/usr/bin/env bash
# Copyright (c) 2026 Joseph Quinn
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Removes the build artifacts of the whole workspace.

set -euo pipefail

# shellcheck source=scripts/lib/env.sh
source "$(dirname "${BASH_SOURCE[0]}")/lib/env.sh"

if [[ "${1:-}" == "-h" || "${1:-}" == "--help" ]]; then
    echo "Usage: scripts/clean.sh [cargo clean arguments]"
    echo
    echo "Remove the build artifacts with \`cargo clean\`."
    exit 0
fi

satellite_run cargo clean --manifest-path "$SATELLITE_ROOT/Cargo.toml" "$@"
