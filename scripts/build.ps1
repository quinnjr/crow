# Copyright (c) 2026 Joseph Quinn
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Builds the `crow` library. The PowerShell version of build.sh.

#Requires -Version 5.1
. (Join-Path $PSScriptRoot 'lib/env.ps1')

$usage = @'
Usage: scripts\build.ps1 [options] [cargo arguments]

Build the crow library with `cargo build`. Cargo's build timings are written
to target\cargo-timings.
'@

try {
    ConvertFrom-CrowArgs $args $usage
    Initialize-CrowEnv
    if ($CrowUseCrown) {
        Write-CrowMessage "Building $CrowProfileName build with crown enabled."
    } else {
        Write-CrowMessage "Building $CrowProfileName build with crown disabled (no JS garbage collection linting)."
    }
    Invoke-CrowCargo 'build' @('--timings')
    $status = $LASTEXITCODE
} finally {
    Restore-CrowEnv
}
exit $status
