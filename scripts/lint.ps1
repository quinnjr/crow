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

Push-Location $CrowRoot
try {
    Write-CrowMessage '==> rustfmt'
    Invoke-CrowCommand 'cargo' (@('fmt', '--') + $CrowRustfmtArgs + @('--check'))
    if ($LASTEXITCODE -ne 0) { $results.rustfmt = 'FAILED' }

    Write-CrowMessage '==> taplo'
    if ((Test-CrowCommand 'taplo') -or (Test-CrowDryRun)) {
        Set-CrowEnv 'RUST_LOG' 'error'
        Invoke-CrowCommand 'taplo' (@('fmt', '--check') + $CrowTomlGlobs)
        if ($LASTEXITCODE -ne 0) { $results.taplo = 'FAILED' }
        Restore-CrowEnv
    } else {
        Write-CrowMessage 'taplo not found. Run scripts\bootstrap.ps1'
        $results.taplo = 'FAILED'
    }

    Write-CrowMessage '==> clippy'
    & (Join-Path $PSScriptRoot 'clippy.ps1') @args
    if ($LASTEXITCODE -ne 0) { $results.clippy = 'FAILED' }
} finally {
    Restore-CrowEnv
    Pop-Location
}

Write-CrowMessage ''
foreach ($step in $results.Keys) { Write-CrowMessage "$($step): $($results[$step])" }
if ($results.Values -contains 'FAILED') { exit 1 }
exit 0
