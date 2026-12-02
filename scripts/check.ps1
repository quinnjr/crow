# Copyright (c) 2026 Joseph Quinn
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Type-checks the `crow` crate without producing build artifacts. The
# PowerShell version of check.sh.

#Requires -Version 5.1
. (Join-Path $PSScriptRoot 'lib/env.ps1')

$usage = @'
Usage: scripts\check.ps1 [options] [cargo arguments]

Type-check the crow crate with `cargo check`.
'@

try {
    ConvertFrom-CrowArgs $args $usage
    Initialize-CrowEnv
    Invoke-CrowCargo 'check'
    $status = $LASTEXITCODE
} finally {
    Restore-CrowEnv
}
exit $status
