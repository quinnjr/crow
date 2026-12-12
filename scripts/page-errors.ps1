# Copyright (c) 2026 Joseph Quinn
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Loads a page headless with the `page_errors` example of the `satellite` crate and
# reports the errors the page raises. The PowerShell version of page-errors.sh.

#Requires -Version 5.1
. (Join-Path $PSScriptRoot 'lib/env.ps1')

$usage = @'
Usage: scripts\page-errors.ps1 [options] [cargo arguments] <url>

Build the page_errors example of the satellite crate, load <url> headless, and
report the errors the page raises: syntax errors, calls to APIs that don't
exist, other uncaught exceptions, unhandled promise rejections, and
console.error and console.warn messages. See docs\goals\gmail.md.

The page runs on Spacey unless --engine says otherwise. Large sites are slow
in a dev build; -r builds an optimized one.

Options:
      --engine ENGINE      The JavaScript engine: spacey (the default) or
                           spidermonkey
      --cookies FILE       Load cookies from FILE, in the Netscape cookies.txt
                           format, to load a page signed in. Keep FILE out of
                           the repository
      --user-agent STRING  Send STRING as the User-Agent
      --wait SECONDS       Keep the page running for SECONDS after it has
                           loaded (default: 10)
      --timeout SECONDS    Give up waiting for the load after SECONDS
                           (default: 120)
      --screenshot FILE    Save a PNG of the page at the end
      --json               Print the report as JSON
      --all-messages       List every message, not only the 20 most frequent
                           of each category

Arguments after -- go to the harness as they are. The exit status is 0 if the
page loaded with no errors, 1 if it raised errors or did not finish loading,
and 2 if the harness failed. Relative paths are relative to the repository
root.
'@

try {
    ConvertFrom-SatelliteArgs $args $usage
    Initialize-SatelliteEnv

    $cargoArgs = @()
    $harnessArgs = @()

    $i = 0
    while ($i -lt $SatelliteCargoArgs.Count) {
        $arg = $SatelliteCargoArgs[$i]
        switch -CaseSensitive -Regex ($arg) {
            '^(--engine|--cookies|--user-agent|--wait|--timeout|--screenshot)$' {
                if ($i + 1 -ge $SatelliteCargoArgs.Count) { Stop-Satellite "$arg needs a value" }
                $i++
                $harnessArgs += @($arg, $SatelliteCargoArgs[$i])
                break
            }
            '^(--engine|--cookies|--user-agent|--wait|--timeout|--screenshot)=' {
                $harnessArgs += $arg
                break
            }
            '^(--json|--all-messages)$' { $harnessArgs += $arg; break }
            '^--$' {
                if ($i + 1 -lt $SatelliteCargoArgs.Count) {
                    $harnessArgs += @($SatelliteCargoArgs[($i + 1)..($SatelliteCargoArgs.Count - 1)])
                }
                $i = $SatelliteCargoArgs.Count
                break
            }
            '^-' { $cargoArgs += $arg; break }
            default { $harnessArgs += $arg }
        }
        $i++
    }

    $script:SatelliteCargoArgs = $cargoArgs
    Invoke-SatelliteCargo 'run' (@('--example', 'page_errors', '--') + $harnessArgs)
    $status = $LASTEXITCODE
} finally {
    Restore-SatelliteEnv
}
exit $status
