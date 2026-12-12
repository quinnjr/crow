# Copyright (c) 2026 Joseph Quinn
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Formats the Rust and TOML files. The PowerShell version of fmt.sh.

#Requires -Version 5.1
. (Join-Path $PSScriptRoot 'lib/env.ps1')

if ($args.Count -gt 0 -and ($args[0] -eq '-h' -or $args[0] -eq '--help')) {
    Write-Output 'Usage: scripts\fmt.ps1'
    Write-Output ''
    Write-Output 'Format Rust files with `cargo fmt` and TOML files with `taplo fmt`.'
    exit 0
}

Push-Location $SatelliteRoot
try {
    Invoke-SatelliteCommand 'cargo' (@('fmt', '--') + $SatelliteRustfmtArgs)
    $status = $LASTEXITCODE
    if ($status -eq 0) {
        if (-not (Test-SatelliteCommand 'taplo') -and -not (Test-SatelliteDryRun)) {
            Stop-Satellite 'taplo not found. Run scripts\bootstrap.ps1'
        }
        Set-SatelliteEnv 'RUST_LOG' 'error'
        Invoke-SatelliteCommand 'taplo' (@('fmt') + $SatelliteTomlGlobs)
        $status = $LASTEXITCODE
    }
} finally {
    Restore-SatelliteEnv
    Pop-Location
}
exit $status
