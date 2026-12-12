#!/usr/bin/env bash
# Copyright (c) 2026 Joseph Quinn
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Checks the formatting of the Rust and TOML files and runs clippy. All three
# checks run even if an earlier one fails.

set -uo pipefail

# shellcheck source=scripts/lib/env.sh
source "$(dirname "${BASH_SOURCE[0]}")/lib/env.sh"

if [[ "${1:-}" == "-h" || "${1:-}" == "--help" ]]; then
    echo "Usage: scripts/lint.sh [clippy.sh arguments]"
    echo
    echo "Check formatting with \`cargo fmt\` and \`taplo fmt\`, then run"
    echo "scripts/clippy.sh, which denies warnings. Arguments go to clippy.sh."
    exit 0
fi

cd "$SATELLITE_ROOT" || exit 1

rustfmt_result="ok"
taplo_result="ok"
clippy_result="ok"

echo "==> rustfmt" >&2
satellite_run cargo fmt -- "${SATELLITE_RUSTFMT_ARGS[@]}" --check || rustfmt_result="FAILED"

echo "==> taplo" >&2
if command -v taplo >/dev/null 2>&1 || [[ "${SATELLITE_DRY_RUN:-0}" == "1" ]]; then
    RUST_LOG=error satellite_run taplo fmt --check "${SATELLITE_TOML_GLOBS[@]}" || taplo_result="FAILED"
else
    echo "taplo not found. Run scripts/bootstrap.sh" >&2
    taplo_result="FAILED"
fi

echo "==> clippy" >&2
"$SATELLITE_ROOT/scripts/clippy.sh" "$@" || clippy_result="FAILED"

{
    echo
    echo "rustfmt: $rustfmt_result"
    echo "taplo: $taplo_result"
    echo "clippy: $clippy_result"
} >&2

[[ "$rustfmt_result$taplo_result$clippy_result" == "okokok" ]]
