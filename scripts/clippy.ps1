# Copyright (c) 2026 Joseph Quinn
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Runs clippy on the `satellite` crate. Warnings are errors. The PowerShell version
# of clippy.sh.

#Requires -Version 5.1
. (Join-Path $PSScriptRoot 'lib/env.ps1')

$usage = @'
Usage: scripts\clippy.ps1 [options] [cargo arguments] ['--' clippy arguments]

Lint the satellite crate with `cargo clippy`. Warnings are always denied.
'@

# TODO(47512): Move the first two to `workspace.lints.clippy` once every
# `Cargo.toml` specifies `lints.workspace = true`.
$lintFlags = @('--deny=clippy::disallowed_types', '--warn=clippy::redundant-clone', '-D', 'warnings')

try {
    ConvertFrom-SatelliteArgs $args $usage
    Initialize-SatelliteEnv
    # The lint flags go after `--`. If the caller already gave one, their flags
    # stay first and ours are added after them.
    if ($SatelliteCargoArgs -contains '--') {
        Invoke-SatelliteCargo 'clippy' $lintFlags
    } else {
        Invoke-SatelliteCargo 'clippy' (@('--') + $lintFlags)
    }
    $status = $LASTEXITCODE
} finally {
    Restore-SatelliteEnv
}
exit $status
