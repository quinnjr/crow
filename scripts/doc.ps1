# Copyright (c) 2026 Joseph Quinn
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Builds the API documentation for the `crow` crate and its dependencies. The
# PowerShell version of doc.sh.

#Requires -Version 5.1
. (Join-Path $PSScriptRoot 'lib/env.ps1')

$usage = @'
Usage: scripts\doc.ps1 [options] [cargo arguments]

Build the API documentation with `cargo doc` into target\doc.
'@

try {
    ConvertFrom-CrowArgs $args $usage
    Initialize-CrowEnv
    Set-CrowEnv 'RUSTC' 'rustc'
    # Documentation errors in one crate shouldn't stop the others from being
    # documented, at the cost of hiding documentation problems.
    Invoke-CrowCargo 'doc' @('--lib', '--keep-going')
    $status = $LASTEXITCODE
    if ($status -eq 0 -and -not (Test-CrowDryRun)) {
        $docs = Join-Path (Get-CrowTargetDir) 'doc'
        New-Item -ItemType Directory -Force -Path $docs | Out-Null
        Copy-Item -Path ([IO.Path]::Combine($CrowRoot, 'etc', 'doc.servo.org', '*')) -Destination $docs -Recurse -Force
    }
} finally {
    Restore-CrowEnv
}
exit $status
