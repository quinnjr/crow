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

cd "$CROW_ROOT"
crow_run cargo fmt --all -- "${CROW_RUSTFMT_ARGS[@]}"
if ! command -v taplo >/dev/null 2>&1 && [[ "${CROW_DRY_RUN:-0}" != "1" ]]; then
    crow_die "taplo not found. Run scripts/bootstrap.sh"
fi
RUST_LOG=error crow_run taplo fmt "${CROW_TOML_GLOBS[@]}"
