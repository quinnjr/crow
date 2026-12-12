# Copyright (c) 2026 Joseph Quinn
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Builds the `satellite` library. The PowerShell version of build.sh.

#Requires -Version 5.1
. (Join-Path $PSScriptRoot 'lib/env.ps1')

$usage = @'
Usage: scripts\build.ps1 [options] [cargo arguments]

Build the satellite library with `cargo build`. Cargo's build timings are written
to target\cargo-timings.
'@

try {
    ConvertFrom-SatelliteArgs $args $usage
    Initialize-SatelliteEnv
    if ($SatelliteUseCrown) {
        Write-SatelliteMessage "Building $SatelliteProfileName build with crown enabled."
    } else {
        Write-SatelliteMessage "Building $SatelliteProfileName build with crown disabled (no JS garbage collection linting)."
    }
    Invoke-SatelliteCargo 'build' @('--timings')
    $status = $LASTEXITCODE
} finally {
    Restore-SatelliteEnv
}
exit $status
