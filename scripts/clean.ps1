# Copyright (c) 2026 Joseph Quinn
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Removes the build artifacts of the whole workspace. The PowerShell version of
# clean.sh.

#Requires -Version 5.1
. (Join-Path $PSScriptRoot 'lib/env.ps1')

if ($args.Count -gt 0 -and ($args[0] -eq '-h' -or $args[0] -eq '--help')) {
    Write-Output 'Usage: scripts\clean.ps1 [cargo clean arguments]'
    Write-Output ''
    Write-Output 'Remove the build artifacts with `cargo clean`.'
    exit 0
}

Invoke-SatelliteCommand 'cargo' (@('clean', '--manifest-path', (Join-Path $SatelliteRoot 'Cargo.toml')) + @($args))
exit $LASTEXITCODE
