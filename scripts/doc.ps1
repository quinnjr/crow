# Copyright (c) 2026 Joseph Quinn
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Builds the API documentation for the `satellite` crate and its dependencies. The
# PowerShell version of doc.sh.

#Requires -Version 5.1
. (Join-Path $PSScriptRoot 'lib/env.ps1')

$usage = @'
Usage: scripts\doc.ps1 [options] [cargo arguments]

Build the API documentation with `cargo doc` into target\doc.
'@

try {
    ConvertFrom-SatelliteArgs $args $usage
    Initialize-SatelliteEnv
    Set-SatelliteEnv 'RUSTC' 'rustc'
    # Documentation errors in one crate shouldn't stop the others from being
    # documented, at the cost of hiding documentation problems.
    Invoke-SatelliteCargo 'doc' @('--lib', '--keep-going')
    $status = $LASTEXITCODE
    if ($status -eq 0 -and -not (Test-SatelliteDryRun)) {
        $docs = Join-Path (Get-SatelliteTargetDir) 'doc'
        New-Item -ItemType Directory -Force -Path $docs | Out-Null
        Copy-Item -Path ([IO.Path]::Combine($SatelliteRoot, 'etc', 'doc.servo.org', '*')) -Destination $docs -Recurse -Force
    }
} finally {
    Restore-SatelliteEnv
}
exit $status
