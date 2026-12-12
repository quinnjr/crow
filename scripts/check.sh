#!/usr/bin/env bash
# Copyright (c) 2026 Joseph Quinn
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Type-checks the `satellite` crate without producing build artifacts.

set -euo pipefail

# shellcheck source=scripts/lib/env.sh
source "$(dirname "${BASH_SOURCE[0]}")/lib/env.sh"

USAGE="Usage: scripts/check.sh [options] [cargo arguments]

Type-check the satellite crate with \`cargo check\`."

satellite_parse_args "$@"
satellite_setup_env
satellite_cargo check
