#!/usr/bin/env bash
# Copyright (c) 2026 Joseph Quinn
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Formats the Rust and TOML files.

set -euo pipefail

# shellcheck source=scripts/lib/env.sh
source "$(dirname "${BASH_SOURCE[0]}")/lib/env.sh"

if [[ "${1:-}" == "-h" || "${1:-}" == "--help" ]]; then
    echo "Usage: scripts/fmt.sh"
    echo
    echo "Format Rust files with \`cargo fmt\` and TOML files with \`taplo fmt\`."
    exit 0
fi

cd "$SATELLITE_ROOT"
satellite_run cargo fmt -- "${SATELLITE_RUSTFMT_ARGS[@]}"
if ! command -v taplo >/dev/null 2>&1 && [[ "${SATELLITE_DRY_RUN:-0}" != "1" ]]; then
    satellite_die "taplo not found. Run scripts/bootstrap.sh"
fi
RUST_LOG=error satellite_run taplo fmt "${SATELLITE_TOML_GLOBS[@]}"
