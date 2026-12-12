# Copyright (c) 2026 Joseph Quinn
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Runs the Criterion benchmarks of the `satellite` crate, or of the packages given
# with -p. The PowerShell version of bench.sh.

#Requires -Version 5.1
. (Join-Path $PSScriptRoot 'lib/env.ps1')

$usage = @'
Usage: scripts\bench.ps1 [options] [cargo arguments] [-- criterion arguments]

Run the Criterion benchmarks with `cargo bench`. Without -p, the benchmarks
of the satellite crate run: page_load, javascript, layout and paint. Only bench
targets run unless cargo arguments select others. The benchmarks use cargo's
bench profile unless -r or --profile is given. Here -d means the bench
profile too, not the dev profile. Reports go to target\criterion, with an HTML report at
target\criterion\report\index.html.

Options:
      --bench NAME          Run only the named benchmark target (repeatable)
      --save-baseline NAME  Save the results as a named baseline
      --baseline NAME       Compare with a saved baseline instead of the last run
      --quick               Run each benchmark for a short time, to check that
                            it works rather than to measure it
      --list                List the benchmarks instead of running them
      --no-run              Compile the benchmarks without running them.
                            Criterion arguments are then ignored

Arguments after -- go to Criterion. A bare word there is a regular expression
that selects benchmarks by name, as in `scripts\bench.ps1 -- 'layout/'`.
'@

try {
    ConvertFrom-SatelliteArgs $args $usage
    Initialize-SatelliteEnv

    # `cargo bench` has no --release flag, so -r names the release profile.
    # Without a profile, or with -d, cargo uses its bench profile: a dev build
    # is not worth measuring. `--profile dev` still asks for one explicitly.
    if ($SatelliteProfileName -ceq 'release') {
        $script:SatelliteProfileArgs = @('--profile', 'release')
    }

    $noRun = $false
    $hasTarget = $false
    $cargoArgs = @()
    $criterionArgs = @()

    $i = 0
    while ($i -lt $SatelliteCargoArgs.Count) {
        $arg = $SatelliteCargoArgs[$i]
        switch -CaseSensitive -Regex ($arg) {
            '^(--save-baseline|--baseline)$' {
                if ($i + 1 -ge $SatelliteCargoArgs.Count -or $SatelliteCargoArgs[$i + 1].StartsWith('-')) {
                    Stop-Satellite "$arg needs a baseline name"
                }
                $i++
                $criterionArgs += @($arg, $SatelliteCargoArgs[$i])
                break
            }
            '^(--save-baseline|--baseline)=' { $criterionArgs += $arg; break }
            '^(--quick|--list)$' { $criterionArgs += $arg; break }
            '^--no-run$' { $noRun = $true; $cargoArgs += $arg; break }
            '^--$' {
                if ($i + 1 -lt $SatelliteCargoArgs.Count) {
                    $criterionArgs += @($SatelliteCargoArgs[($i + 1)..($SatelliteCargoArgs.Count - 1)])
                }
                $i = $SatelliteCargoArgs.Count
                break
            }
            '^(--lib|--bins|--bin|--examples|--example|--tests|--test|--benches|--bench|--all-targets|--doc)$' {
                $hasTarget = $true
                $cargoArgs += $arg
                break
            }
            '^(--bin|--example|--test|--bench)=' { $hasTarget = $true; $cargoArgs += $arg; break }
            default { $cargoArgs += $arg }
        }
        $i++
    }

    # Unless the caller picked targets, run only the bench targets. A library's
    # libtest harness would also run otherwise, and it rejects Criterion's flags.
    if (-not $hasTarget) { $cargoArgs += @('--bench', '*') }

    $script:SatelliteCargoArgs = $cargoArgs
    $extra = @()
    if (-not $noRun) {
        $extra += '--no-fail-fast'
        if ($criterionArgs.Count -gt 0) { $extra += @('--') + $criterionArgs }
    }
    Invoke-SatelliteCargo 'bench' $extra
    $status = $LASTEXITCODE
} finally {
    Restore-SatelliteEnv
}
exit $status
