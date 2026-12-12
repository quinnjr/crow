#!/usr/bin/env bash
# Copyright (c) 2026 Joseph Quinn
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Loads a page headless with the `page_errors` example of the `satellite` crate and
# reports the errors the page raises.

set -euo pipefail

# shellcheck source=scripts/lib/env.sh
source "$(dirname "${BASH_SOURCE[0]}")/lib/env.sh"

USAGE="Usage: scripts/page-errors.sh [options] [cargo arguments] <url>

Build the page_errors example of the satellite crate, load <url> headless, and
report the errors the page raises: syntax errors, calls to APIs that don't
exist, other uncaught exceptions, unhandled promise rejections, and
console.error and console.warn messages. See docs/goals/gmail.md.

The page runs on Spacey unless --engine says otherwise. Large sites are slow
in a dev build; -r builds an optimized one.

Options:
      --engine ENGINE      The JavaScript engine: spacey (the default) or
                           spidermonkey
      --cookies FILE       Load cookies from FILE, in the Netscape cookies.txt
                           format, to load a page signed in. Keep FILE out of
                           the repository
      --user-agent STRING  Send STRING as the User-Agent
      --wait SECONDS       Keep the page running for SECONDS after it has
                           loaded (default: 10)
      --timeout SECONDS    Give up waiting for the load after SECONDS
                           (default: 120)
      --screenshot FILE    Save a PNG of the page at the end
      --json               Print the report as JSON
      --all-messages       List every message, not only the 20 most frequent
                           of each category

Arguments after -- go to the harness as they are. The exit status is 0 if the
page loaded with no errors, 1 if it raised errors or did not finish loading,
and 2 if the harness failed. Relative paths are relative to the repository
root."

satellite_parse_args "$@"
satellite_setup_env

cargo_args=()
harness_args=()

set -- ${SATELLITE_CARGO_ARGS[@]+"${SATELLITE_CARGO_ARGS[@]}"}
while (($# > 0)); do
    case "$1" in
        --engine | --cookies | --user-agent | --wait | --timeout | --screenshot)
            (($# >= 2)) || satellite_die "$1 needs a value"
            harness_args+=("$1" "$2")
            shift
            ;;
        --engine=* | --cookies=* | --user-agent=* | --wait=* | --timeout=* | --screenshot=* | \
            --json | --all-messages)
            harness_args+=("$1")
            ;;
        --)
            shift
            harness_args+=("$@")
            break
            ;;
        -*) cargo_args+=("$1") ;;
        *) harness_args+=("$1") ;;
    esac
    shift
done

SATELLITE_CARGO_ARGS=(${cargo_args[@]+"${cargo_args[@]}"})
satellite_cargo run --example page_errors -- ${harness_args[@]+"${harness_args[@]}"}
