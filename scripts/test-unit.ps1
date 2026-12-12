# Copyright (c) 2026 Joseph Quinn
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Runs the Rust unit tests with cargo-nextest, or the doc tests with --doc. The
# PowerShell version of test-unit.sh.

#Requires -Version 5.1
. (Join-Path $PSScriptRoot 'lib/env.ps1')

$usage = @'
Usage: scripts\test-unit.ps1 [options] [-p CRATE]... [cargo arguments]

Run the unit tests. Without -p, every crate in tests\unit and every crate
with its own tests is tested.

Options:
      --doc                   Run the doc tests with `cargo test --doc`
      --bench                 Run the benchmarks with `cargo bench`
      --nextest-profile NAME  Use the named nextest profile
      --nocapture             Show the output of passing tests
'@

$selfContained = @(Get-Content (Join-Path $PSScriptRoot 'lib/unit-test-crates.txt') |
    Where-Object { $_ -notmatch '^\s*(#|$)' } | ForEach-Object { $_.Trim() })

try {
    ConvertFrom-SatelliteArgs $args $usage
    Initialize-SatelliteEnv

    $mode = 'nextest'
    $nextestProfile = ''
    $nocapture = $false
    $noRun = $false
    $requested = @()
    $rest = @()

    $i = 0
    while ($i -lt $SatelliteCargoArgs.Count) {
        $arg = $SatelliteCargoArgs[$i]
        switch -CaseSensitive -Regex ($arg) {
            '^--doc$' { $mode = 'doc'; break }
            '^--bench$' { $mode = 'bench'; break }
            '^--nocapture$' { $nocapture = $true; break }
            '^--nextest-profile$' {
                if ($i + 1 -ge $SatelliteCargoArgs.Count) { Stop-Satellite '--nextest-profile needs a profile name' }
                $i++
                $nextestProfile = $SatelliteCargoArgs[$i]
                break
            }
            '^--nextest-profile=' { $nextestProfile = $arg.Substring('--nextest-profile='.Length); break }
            '^(-p|--package)$' { $i++; $requested += $SatelliteCargoArgs[$i]; break }
            '^--package=' { $requested += $arg.Substring('--package='.Length); break }
            '^--no-run$' { $noRun = $true; $rest += $arg; break }
            '^--$' {
                $rest += @($SatelliteCargoArgs[$i..($SatelliteCargoArgs.Count - 1)])
                $i = $SatelliteCargoArgs.Count
                break
            }
            default { $rest += $arg }
        }
        $i++
    }

    # Work out the packages. A crate in tests/unit/<name> is called <name>_tests.
    $packages = @()
    if ($requested.Count -gt 0) {
        foreach ($crate in $requested) {
            if ($selfContained -contains $crate) {
                $packages += @('-p', $crate)
            } else {
                $packages += @('-p', "$($crate -replace '_tests$', '')_tests")
            }
        }
    } else {
        foreach ($directory in (Get-ChildItem -Directory -Path ([IO.Path]::Combine($SatelliteRoot, 'tests', 'unit')) | Sort-Object Name)) {
            $packages += @('-p', "$($directory.Name)_tests")
        }
        foreach ($crate in $selfContained) { $packages += @('-p', $crate) }
    }

    $arguments = @()
    switch ($mode) {
        'nextest' {
            $arguments += @('nextest', 'run')
            # nextest's own --profile selects a nextest profile, so the cargo
            # profile has a different name there.
            if ($SatelliteProfileName -eq 'release') {
                $arguments += '--release'
            } elseif ($SatelliteProfileName -ne 'dev') {
                $arguments += @('--cargo-profile', $SatelliteProfileName)
            }
            if ($nextestProfile) { $arguments += @('--profile', $nextestProfile) }
        }
        'doc' { $arguments += @('test', '--doc') + $SatelliteProfileArgs }
        'bench' { $arguments += @('bench') + $SatelliteProfileArgs }
    }

    $arguments += $packages
    # Features can only be given for the `satellite` crate, as satellite/<feature>. When
    # it is tested, it gets the engine features, as in a build. Otherwise only
    # the caller's features are passed on.
    if ($requested.Count -eq 0 -or $requested -contains 'satellite') {
        $arguments += @('--features', (($SatelliteEngineFeatures | ForEach-Object { "satellite/$_" }) -join ' '))
    } elseif ($SatelliteExtraFeatures.Count -gt 0) {
        $arguments += @('--features', ($SatelliteExtraFeatures -join ' '))
    }
    if (-not $noRun) { $arguments += '--no-fail-fast' }
    if ($nocapture -and $mode -eq 'nextest') { $arguments += '--nocapture' }
    $arguments += $rest
    if ($nocapture -and $mode -ne 'nextest') { $arguments += @('--', '--nocapture') }

    Push-Location $SatelliteRoot
    try {
        Invoke-SatelliteCommand 'cargo' $arguments
        $status = $LASTEXITCODE
    } finally {
        Pop-Location
    }
} finally {
    Restore-SatelliteEnv
}
exit $status
