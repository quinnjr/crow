# Copyright (c) 2026 Joseph Quinn
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Builds and runs the fuzz targets in `fuzz/` with cargo-fuzz and libFuzzer.
# The PowerShell version of fuzz.sh.

#Requires -Version 5.1
. (Join-Path $PSScriptRoot 'lib/env.ps1')

# The libFuzzer flags every target gets. A test input that runs for more than
# 10 seconds or takes more than 4 GiB is reported as a bug: web content must
# not be able to hang the engine or exhaust its memory.
$SatelliteFuzzDefaultFlags = @(
    '-timeout=10'
    '-rss_limit_mb=4096'
    '-malloc_limit_mb=4096'
    '-print_final_stats=1'
)

$usage = @"
Usage: scripts\fuzz.ps1 COMMAND [options] [TARGET...] [-- libFuzzer flags]

Commands:
  list                 List the fuzz targets
  build [TARGET...]    Build the targets, all of them by default
  run TARGET           Fuzz TARGET until it finds a crash or is stopped
  smoke [TARGET...]    Fuzz each target for a short time (60 seconds unless
                       --time is given), all of them by default
  cmin TARGET          Minimize the corpus of TARGET
  tmin TARGET FILE     Minimize an input that makes TARGET crash
  coverage TARGET      Collect coverage of TARGET's corpus and seeds

Options:
      --time SECONDS        Stop fuzzing each target after SECONDS
  -j, --jobs N              Fuzz with N processes (run)
  -s, --sanitizer NAME      address (the default), leak, memory, thread or none
      --no-debug-assertions Build without debug assertions and overflow checks
  -h, --help                Show this help

Flags after -- go to libFuzzer, after the defaults, so they win. The defaults
are $($SatelliteFuzzDefaultFlags -join ' '),
then the target's dictionary in fuzz\dictionaries and its flags in fuzz\options.

New inputs go to fuzz\corpus\TARGET, and crashes to fuzz\artifacts\TARGET. The
seeds in fuzz\seeds\TARGET are read but never changed.

cargo-fuzz needs a nightly toolchain: set SATELLITE_FUZZ_TOOLCHAIN to use another
one than ``nightly``. Install it with ``cargo +nightly install cargo-fuzz``. Set
SATELLITE_DRY_RUN=1 to print the commands instead of running them.
"@

$FuzzDir = Join-Path $SatelliteRoot 'fuzz'
$Toolchain = if ($env:SATELLITE_FUZZ_TOOLCHAIN) { $env:SATELLITE_FUZZ_TOOLCHAIN } else { 'nightly' }
$SmokeSeconds = 60

$command = ''
$time = ''
$sanitizer = 'address'
$debugAssertions = $true
$jobsArgs = @()
$positional = @()
$fuzzerFlags = @()

# Get-FuzzTarget returns every fuzz target, or the ones named on the command
# line.
function Get-FuzzTarget {
    if ($positional.Count -gt 0) {
        foreach ($target in $positional) { Assert-FuzzTarget $target }
        return $positional
    }
    return @(Get-ChildItem -File -Filter '*.rs' -Path (Join-Path $FuzzDir 'fuzz_targets') |
        Sort-Object Name | ForEach-Object { $_.BaseName })
}

function Assert-FuzzTarget([string]$Target) {
    if (-not (Test-Path -PathType Leaf -Path ([IO.Path]::Combine($FuzzDir, 'fuzz_targets', "$Target.rs")))) {
        Stop-Satellite "no fuzz target named ``$Target``. Run ``scripts\fuzz.ps1 list`` to see them."
    }
}

# Get-FuzzFlag TARGET returns the libFuzzer flags for TARGET: the defaults,
# its dictionary, the flags in its options file, the time limit, and last the
# flags given after --.
function Get-FuzzFlag([string]$Target) {
    $flags = @($SatelliteFuzzDefaultFlags)
    $dictionary = [IO.Path]::Combine($FuzzDir, 'dictionaries', "$Target.dict")
    if (Test-Path -PathType Leaf -Path $dictionary) { $flags += "-dict=$dictionary" }
    $options = [IO.Path]::Combine($FuzzDir, 'options', "$Target.options")
    if (Test-Path -PathType Leaf -Path $options) {
        $flags += @(Get-Content -Path $options | ForEach-Object { $_.Trim() } |
            Where-Object { $_ -ne '' -and -not $_.StartsWith('#') })
    }
    if ($time -ne '') { $flags += "-max_total_time=$time" }
    return @($flags + $fuzzerFlags)
}

# Get-CorpusDir TARGET returns the corpus directories for TARGET. The one that
# libFuzzer writes new inputs to comes first; the seeds are only read.
function Get-CorpusDir([string]$Target) {
    $dirs = @([IO.Path]::Combine($FuzzDir, 'corpus', $Target))
    $seeds = [IO.Path]::Combine($FuzzDir, 'seeds', $Target)
    if (Test-Path -PathType Container -Path $seeds) { $dirs += $seeds }
    return $dirs
}

# Invoke-CargoFuzz SUBCOMMAND ARGS runs cargo-fuzz with the build options.
function Invoke-CargoFuzz([string]$Subcommand, [string[]]$Arguments = @()) {
    # cargo-fuzz builds for the target it was itself built for, unless told.
    # A musl build of it (cargo-binstall's) would build the targets for musl,
    # which links libc statically, and the sanitizers refuse that.
    $hostTarget = ((& rustc -vV) | Where-Object { $_ -like 'host: *' }) -replace '^host: ', ''
    $cargoArgs = @("+$Toolchain", 'fuzz', $Subcommand, '--fuzz-dir', $FuzzDir, '--target', $hostTarget)
    # Coverage builds use their own instrumentation, not a sanitizer.
    if ($Subcommand -ne 'coverage') { $cargoArgs += @('--sanitizer', $sanitizer) }
    # cargo-fuzz builds with optimizations either way. --release is how it is
    # told to leave out the debug assertions and overflow checks.
    if ($debugAssertions) { $cargoArgs += '--debug-assertions' } else { $cargoArgs += '--release' }
    Invoke-SatelliteCommand 'cargo' (@($cargoArgs) + @($Arguments))
}

# Invoke-Fuzz TARGET runs libFuzzer on TARGET with its corpus, seeds and flags.
function Invoke-Fuzz([string]$Target) {
    $dirs = @(Get-CorpusDir $Target)
    $flags = @(Get-FuzzFlag $Target)
    if (-not (Test-SatelliteDryRun)) { New-Item -ItemType Directory -Force -Path $dirs[0] | Out-Null }
    Invoke-CargoFuzz 'run' (@($jobsArgs) + @($Target) + $dirs + @('--') + $flags)
}

# Assert-ArgCount COUNT WHAT stops unless exactly COUNT arguments follow the
# command, and checks that the first one names a target.
function Assert-ArgCount([int]$Count, [string]$What) {
    if ($positional.Count -ne $Count) { Stop-Satellite "$command needs $What. Run ``scripts\fuzz.ps1 --help``." }
    Assert-FuzzTarget $positional[0]
}

$arguments = @($args)
$i = 0
while ($i -lt $arguments.Count) {
    $arg = [string]$arguments[$i]
    switch -CaseSensitive -Regex ($arg) {
        '^(-h|--help)$' {
            Write-Output $usage
            exit 0
        }
        '^--time$' {
            if ($i + 1 -ge $arguments.Count) { Stop-Satellite '--time needs a number of seconds' }
            $i++
            $time = [string]$arguments[$i]
            break
        }
        '^--time=' { $time = $arg.Substring('--time='.Length); break }
        '^(-j|--jobs)$' {
            if ($i + 1 -ge $arguments.Count) { Stop-Satellite "$arg needs a number of processes" }
            $i++
            $jobsArgs = @('--jobs', [string]$arguments[$i])
            break
        }
        '^--jobs=' { $jobsArgs = @('--jobs', $arg.Substring('--jobs='.Length)); break }
        '^(-s|--sanitizer)$' {
            if ($i + 1 -ge $arguments.Count) { Stop-Satellite "$arg needs a sanitizer name" }
            $i++
            $sanitizer = [string]$arguments[$i]
            break
        }
        '^--sanitizer=' { $sanitizer = $arg.Substring('--sanitizer='.Length); break }
        '^--no-debug-assertions$' { $debugAssertions = $false; break }
        '^--$' {
            if ($i + 1 -lt $arguments.Count) {
                $fuzzerFlags = @($arguments[($i + 1)..($arguments.Count - 1)] | ForEach-Object { [string]$_ })
            }
            $i = $arguments.Count
            break
        }
        '^-' { Stop-Satellite "unknown option ``$arg``. Pass libFuzzer flags after --." }
        default {
            if ($command -eq '') { $command = $arg } else { $positional += $arg }
        }
    }
    $i++
}

if ($time -ne '' -and $time -notmatch '^[0-9]+$') {
    Stop-Satellite "--time needs a whole number of seconds, not ``$time``"
}
if (@('address', 'leak', 'memory', 'thread', 'none') -notcontains $sanitizer) {
    Stop-Satellite "unknown sanitizer ``$sanitizer``: use address, leak, memory, thread or none"
}
if (@('list', '') -notcontains $command -and -not (Test-SatelliteDryRun) -and -not (Test-SatelliteCommand 'cargo-fuzz')) {
    Stop-Satellite "cargo-fuzz not found. Install it with ``cargo +$Toolchain install cargo-fuzz --locked``."
}

$status = 0
try {
    # Leak reports go through the same suppressions as for the unit tests.
    Initialize-SatelliteEnv

    switch -CaseSensitive ($command) {
        'list' {
            Get-FuzzTarget | ForEach-Object { Write-Output $_ }
        }
        'build' {
            if ($positional.Count -eq 0) {
                Invoke-CargoFuzz 'build'
                $status = $LASTEXITCODE
            } else {
                foreach ($target in (Get-FuzzTarget)) {
                    Invoke-CargoFuzz 'build' @($target)
                    if ($LASTEXITCODE -ne 0) { $status = $LASTEXITCODE; break }
                }
            }
        }
        'run' {
            Assert-ArgCount 1 'one target'
            Invoke-Fuzz $positional[0]
            $status = $LASTEXITCODE
        }
        'smoke' {
            if ($time -eq '') { $time = [string]$SmokeSeconds }
            $failed = @()
            foreach ($target in (Get-FuzzTarget)) {
                Write-SatelliteMessage "=== $target, for $time seconds"
                Invoke-Fuzz $target
                if ($LASTEXITCODE -ne 0) { $failed += $target }
            }
            if ($failed.Count -gt 0) {
                Stop-Satellite "fuzzing found a problem in: $($failed -join ' '). The inputs are in fuzz\artifacts."
            }
        }
        'cmin' {
            Assert-ArgCount 1 'one target'
            $time = ''
            $flags = @(Get-FuzzFlag $positional[0])
            Invoke-CargoFuzz 'cmin' (@($positional[0], [IO.Path]::Combine($FuzzDir, 'corpus', $positional[0]), '--') + $flags)
            $status = $LASTEXITCODE
        }
        'tmin' {
            Assert-ArgCount 2 'a target and an input file'
            $tminArgs = @($positional[0], $positional[1])
            if ($fuzzerFlags.Count -gt 0) { $tminArgs += @('--') + $fuzzerFlags }
            Invoke-CargoFuzz 'tmin' $tminArgs
            $status = $LASTEXITCODE
        }
        'coverage' {
            Assert-ArgCount 1 'one target'
            $coverageArgs = @($positional[0]) + @(Get-CorpusDir $positional[0])
            if ($fuzzerFlags.Count -gt 0) { $coverageArgs += @('--') + $fuzzerFlags }
            Invoke-CargoFuzz 'coverage' $coverageArgs
            $status = $LASTEXITCODE
        }
        '' {
            Write-SatelliteMessage $usage
            $status = 1
        }
        default {
            Stop-Satellite "unknown command ``$command``. Run ``scripts\fuzz.ps1 --help``."
        }
    }
} finally {
    Restore-SatelliteEnv
}
exit $status
