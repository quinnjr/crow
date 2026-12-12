# Copyright (c) 2026 Joseph Quinn
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Reads the crates whose unit tests live in the crate itself from
# unit-test-crates.txt. Other unit tests are in `tests/unit/<name>`, in a crate
# called `<name>_tests`.

# shellcheck shell=bash
SATELLITE_SELF_CONTAINED_TESTS=()
while IFS= read -r crate; do
    SATELLITE_SELF_CONTAINED_TESTS+=("$crate")
done < <(grep -v -e '^[[:space:]]*#' -e '^[[:space:]]*$' "$(dirname "${BASH_SOURCE[0]}")/unit-test-crates.txt")
