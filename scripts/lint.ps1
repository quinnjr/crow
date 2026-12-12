# Copyright (c) 2026 Joseph Quinn
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Checks the formatting of the Rust and TOML files and runs clippy. All three
# checks run even if an earlier one fails. The PowerShell version of lint.sh.

#Requires -Version 5.1
. (Join-Path $PSScriptRoot 'lib/env.ps1')

if ($args.Count -gt 0 -and ($args[0] -eq '-h' -or $args[0] -eq '--help')) {
    Write-Output 'Usage: scripts\lint.ps1 [clippy.ps1 arguments]'
    Write-Output ''
    Write-Output 'Check formatting with `cargo fmt` and `taplo fmt`, then run'
    Write-Output 'scripts\clippy.ps1, which denies warnings. Arguments go to clippy.ps1.'
    exit 0
}

$results = [ordered]@{ rustfmt = 'ok'; taplo = 'ok'; clippy = 'ok' }

Push-Location $SatelliteRoot
try {
    Write-SatelliteMessage '==> rustfmt'
    Invoke-SatelliteCommand 'cargo' (@('fmt', '--') + $SatelliteRustfmtArgs + @('--check'))
    if ($LASTEXITCODE -ne 0) { $results.rustfmt = 'FAILED' }

    Write-SatelliteMessage '==> taplo'
    if ((Test-SatelliteCommand 'taplo') -or (Test-SatelliteDryRun)) {
        Set-SatelliteEnv 'RUST_LOG' 'error'
        Invoke-SatelliteCommand 'taplo' (@('fmt', '--check') + $SatelliteTomlGlobs)
        if ($LASTEXITCODE -ne 0) { $results.taplo = 'FAILED' }
        Restore-SatelliteEnv
    } else {
        Write-SatelliteMessage 'taplo not found. Run scripts\bootstrap.ps1'
        $results.taplo = 'FAILED'
    }

    Write-SatelliteMessage '==> clippy'
    & (Join-Path $PSScriptRoot 'clippy.ps1') @args
    if ($LASTEXITCODE -ne 0) { $results.clippy = 'FAILED' }
} finally {
    Restore-SatelliteEnv
    Pop-Location
}

Write-SatelliteMessage ''
foreach ($step in $results.Keys) { Write-SatelliteMessage "$($step): $($results[$step])" }
if ($results.Values -contains 'FAILED') { exit 1 }
exit 0
