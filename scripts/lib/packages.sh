# Copyright (c) 2026 Joseph Quinn
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# The crates whose unit tests live in the crate itself. Other unit tests are
# in `tests/unit/<name>`, in a crate called `<name>_tests`.

# shellcheck shell=bash
# shellcheck disable=SC2034  # Read by test-unit.sh.
CROW_SELF_CONTAINED_TESTS=(
    servo-background-hang-monitor
    servo-base
    servo-constellation
    servo-devtools
    servo-fonts
    servo-hyper-serde
    servo-layout
    servo-layout-api
    crow
    servo-metrics
    servo-media-gstreamer
    servo-net
    servo-net-traits
    servo-paint
    servo-paint-api
    servo-pixels
    servo-script-traits
    servo-script-bindings
    selectors
    servo-config
    servo-url
    servo-storage
    servo-storage-traits
    servo-xpath
    servo-deny-public-fields
    servo-dom-struct
    servo-webvtt
    servo-webgl
)
