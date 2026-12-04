# Copyright (c) 2026 Joseph Quinn
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Runs the Criterion benchmarks of the `crow` crate, or of the packages given
# with -p. The PowerShell version of bench.sh.

#Requires -Version 5.1
. (Join-Path $PSScriptRoot 'lib/env.ps1')

$usage = @'
Usage: scripts\bench.ps1 [options] [cargo arguments] [-- criterion arguments]

Run the Criterion benchmarks with `cargo bench`. Without -p, the benchmarks
of the crow crate run: page_load, javascript, layout and paint. They use
cargo's bench profile unless --release or --profile is given. Reports go to
target\criterion, with an HTML report at target\criterion\report\index.html.

Options:
      --bench NAME          Run only the named benchmark target (repeatable)
      --save-baseline NAME  Save the results as a named baseline
      --baseline NAME       Compare with a saved baseline instead of the last run
      --quick               Run each benchmark for a short time, to check that
                            it works rather than to measure it
      --list                List the benchmarks instead of running them
      --no-run              Compile the benchmarks without running them

Arguments after -- go to Criterion. A bare word there is a regular expression
that selects benchmarks by name, as in `scripts\bench.ps1 -- 'layout/'`.
'@

try {
    ConvertFrom-CrowArgs $args $usage
    Initialize-CrowEnv

    # `cargo bench` has no --release flag, and builds with the bench profile by
    # default. A dev build is not worth measuring, so -d also means that profile.
    if ($CrowProfileName -eq 'dev') {
        $script:CrowProfileArgs = @()
    } else {
        $script:CrowProfileArgs = @('--profile', $CrowProfileName)
    }

    $noRun = $false
    $cargoArgs = @()
    $criterionArgs = @()

    $i = 0
    while ($i -lt $CrowCargoArgs.Count) {
        $arg = $CrowCargoArgs[$i]
        switch -CaseSensitive -Regex ($arg) {
            '^(--save-baseline|--baseline)$' {
                if ($i + 1 -ge $CrowCargoArgs.Count) { Stop-Crow "$arg needs a baseline name" }
                $i++
                $criterionArgs += @($arg, $CrowCargoArgs[$i])
                break
            }
            '^(--save-baseline|--baseline)=' { $criterionArgs += $arg; break }
            '^(--quick|--list)$' { $criterionArgs += $arg; break }
            '^--no-run$' { $noRun = $true; $cargoArgs += $arg; break }
            '^--$' {
                if ($i + 1 -lt $CrowCargoArgs.Count) {
                    $criterionArgs += @($CrowCargoArgs[($i + 1)..($CrowCargoArgs.Count - 1)])
                }
                $i = $CrowCargoArgs.Count
                break
            }
            default { $cargoArgs += $arg }
        }
        $i++
    }

    $script:CrowCargoArgs = $cargoArgs
    $extra = @()
    if (-not $noRun) {
        $extra += '--no-fail-fast'
        if ($criterionArgs.Count -gt 0) { $extra += @('--') + $criterionArgs }
    }
    Invoke-CrowCargo 'bench' $extra
    $status = $LASTEXITCODE
} finally {
    Restore-CrowEnv
}
exit $status
