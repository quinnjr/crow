# Copyright (c) 2026 Joseph Quinn
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Tests for the PowerShell scripts in `scripts/`. Run with `pwsh scripts/tests/run.ps1`.
#
# Most tests run a script in a child PowerShell with `SATELLITE_DRY_RUN=1`, which
# prints the commands instead of running them, and check what was printed.
# `SATELLITE_PLATFORM` makes the scripts behave as they would on another system.

#Requires -Version 5.1
Set-StrictMode -Version 3
$ErrorActionPreference = 'Stop'

$Root = (Resolve-Path ([IO.Path]::Combine($PSScriptRoot, '..', '..'))).Path
$Scripts = Join-Path $Root 'scripts'
$PowerShell = (Get-Process -Id $PID).Path
$Sep = [IO.Path]::DirectorySeparatorChar
$script:Passed = 0
$script:Failed = 0
$script:Out = ''
$script:Err = ''
$script:Status = 0
$TempDirs = New-Object System.Collections.Generic.List[string]

function New-TempDir {
    $dir = Join-Path ([IO.Path]::GetTempPath()) ([IO.Path]::GetRandomFileName())
    New-Item -ItemType Directory -Path $dir | Out-Null
    $TempDirs.Add($dir)
    return $dir
}

function Pass { $script:Passed++ }
function Fail([string]$Name, [string[]]$Details) {
    $script:Failed++
    Write-Output "FAIL: $Name"
    foreach ($line in $Details) { Write-Output "      $line" }
}

function Expect-Contains([string]$Name, [string]$Haystack, [string]$Needle) {
    if ($Haystack.Contains($Needle)) { Pass } else { Fail $Name @("expected to find: $Needle", "in: $Haystack") }
}
function Expect-NotContains([string]$Name, [string]$Haystack, [string]$Needle) {
    if (-not $Haystack.Contains($Needle)) { Pass } else { Fail $Name @("expected not to find: $Needle", "in: $Haystack") }
}
function Expect-EndsWith([string]$Name, [string]$Haystack, [string]$Needle) {
    if ($Haystack.TrimEnd().EndsWith($Needle)) { Pass } else { Fail $Name @("expected to end with: $Needle", "in: $Haystack") }
}
function Expect-Status([string]$Name, [int]$Expected) {
    if ($script:Status -eq $Expected) { Pass } else { Fail $Name @("expected exit status $Expected, got $($script:Status)", "stderr: $($script:Err)") }
}
function Expect-Equal([string]$Name, [string]$Actual, [string]$Expected) {
    if ($Actual -ceq $Expected) { Pass } else { Fail $Name @("expected: $Expected", "actual:   $Actual") }
}

# Set-TestEnv NAME VALUE sets an environment variable, or removes it when VALUE
# is $null. ([Environment]::SetEnvironmentVariable would set it to empty.)
function Set-TestEnv([string]$Name, $Value) {
    if ($null -eq $Value) {
        Remove-Item -Path "env:$Name" -ErrorAction SilentlyContinue
    } else {
        Set-Item -Path "env:$Name" -Value $Value
    }
}

# Invoke-Script NAME [ARGS...] runs scripts/NAME in a child PowerShell. Fills
# Out, Err and Status. Environment variables in $Env (a hashtable) are set for
# the run; a $null value removes the variable.
function Invoke-Script([string]$Name, [string[]]$Arguments = @(), [hashtable]$Env = @{}, [switch]$Real) {
    $saved = @{}
    $all = @{ SATELLITE_DRY_RUN = '1'; CARGO_BUILD_RUSTC = $null; SATELLITE_PLATFORM = $null }
    if ($Real) { $all['SATELLITE_DRY_RUN'] = $null }
    foreach ($key in $Env.Keys) { $all[$key] = $Env[$key] }
    foreach ($key in $all.Keys) {
        $saved[$key] = [Environment]::GetEnvironmentVariable($key)
        Set-TestEnv $key $all[$key]
    }
    $errFile = Join-Path (New-TempDir) 'stderr'
    try {
        $output = & $PowerShell -NoProfile -NonInteractive -File (Join-Path $Scripts $Name) @Arguments 2>$errFile
        $script:Status = $LASTEXITCODE
    } finally {
        foreach ($key in $saved.Keys) { Set-TestEnv $key $saved[$key] }
    }
    $script:Out = ($output | Out-String)
    $script:Err = (Get-Content -Raw -Path $errFile -ErrorAction SilentlyContinue)
    if ($null -eq $script:Err) { $script:Err = '' }
}

$Manifest = [IO.Path]::Combine($Root, 'src', 'servo', 'Cargo.toml')
$DefaultFeatures = "--features 'background_hang_monitor bluetooth default_web_features gamepad testbinding media-gstreamer'"

try {
    # --- check.ps1 ----------------------------------------------------------

    Invoke-Script 'check.ps1' -Env @{ SATELLITE_PLATFORM = 'linux' }
    Expect-Contains 'check: runs cargo check' $Out 'cargo check --manifest-path'
    Expect-Contains 'check: uses the satellite manifest' $Out $Manifest
    Expect-Contains 'check: default features' $Out $DefaultFeatures

    Invoke-Script 'check.ps1' -Env @{ SATELLITE_PLATFORM = 'windows' }
    Expect-Contains 'check on Windows: adds no-wgl' $Out "media-gstreamer no-wgl'"
    Expect-NotContains 'check on Windows: does not ask for MozTools' $Err 'MozTools'

    Invoke-Script 'check.ps1' @('--no-media') -Env @{ SATELLITE_PLATFORM = 'linux' }
    Expect-NotContains 'check --no-media: drops media-gstreamer' $Out 'media-gstreamer'
    Expect-Contains 'check --no-media: keeps the other features' $Out 'gamepad testbinding'

    Invoke-Script 'check.ps1' @('--features', 'a b') -Env @{ SATELLITE_PLATFORM = 'linux' }
    Expect-Contains 'check --features: appends to the defaults' $Out "testbinding media-gstreamer a b'"

    Invoke-Script 'check.ps1' @('--features=c') -Env @{ SATELLITE_PLATFORM = 'linux' }
    Expect-Contains 'check --features=: appends to the defaults' $Out "media-gstreamer c'"

    Invoke-Script 'check.ps1' @('-p', 'satellite-macros')
    Expect-Contains 'check -p: passes the package' $Out '-p satellite-macros'
    Expect-NotContains 'check -p: no default features' $Out '--features'

    # With -p, features can only be given for the satellite crate, so when satellite is
    # one of the packages its features are named satellite/<feature>.
    Invoke-Script 'check.ps1' @('-p', 'satellite', '-p', 'satellite-macros') -Env @{ SATELLITE_PLATFORM = 'linux' }
    Expect-Contains 'check -p satellite: the engine features, for satellite' $Out "--features 'satellite/background_hang_monitor satellite/bluetooth"
    Expect-Contains 'check -p satellite: all the default features' $Out 'satellite/media-gstreamer'

    Invoke-Script 'check.ps1' @('-p', 'satellite-macros', '--package=satellite', '--no-media', '--features', 'foo') -Env @{ SATELLITE_PLATFORM = 'linux' }
    Expect-Contains 'check --package=satellite: the caller''s features, for satellite' $Out 'satellite/foo'
    Expect-NotContains 'check -p satellite --no-media: no media feature' $Out 'media-gstreamer'

    # Cargo's -pNAME form selects a package too.
    Invoke-Script 'check.ps1' @('-psatellite') -Env @{ SATELLITE_PLATFORM = 'linux' }
    Expect-Contains 'check -psatellite: the engine features, for satellite' $Out 'satellite/bluetooth'
    Expect-Contains 'check -psatellite: passed to cargo as -p satellite' $Out '-p satellite'

    # A feature that already names its crate keeps its name.
    Invoke-Script 'check.ps1' @('-p', 'satellite', '--features', 'stylo/foo') -Env @{ SATELLITE_PLATFORM = 'linux' }
    Expect-Contains 'check -p satellite --features crate/feature: kept as it is' $Out ' stylo/foo'
    Expect-NotContains 'check -p satellite --features crate/feature: no satellite/ prefix' $Out 'satellite/stylo/foo'

    # crown is a feature of satellite only, so with -p and no
    # satellite --use-crown adds no feature, as mach did.
    Invoke-Script 'check.ps1' @('--use-crown', '-p', 'satellite-macros')
    Expect-NotContains 'check --use-crown -p: no crown feature for another crate' $Out '--features'

    Invoke-Script 'test-unit.ps1' @('-p', 'satellite-macros', '--use-crown')
    Expect-NotContains 'test-unit --use-crown -p: no crown feature for another crate' $Out '--features'

    Invoke-Script 'check.ps1' @('-p', 'satellite-macros', '--features', 'x')
    Expect-Contains 'check -p --features: keeps the given feature' $Out '--features x'
    Expect-NotContains 'check -p --features: no default features' $Out 'bluetooth'

    Invoke-Script 'check.ps1' @('--manifest-path', 'other/Cargo.toml')
    Expect-Equal 'check --manifest-path: only the caller''s manifest' ([regex]::Matches($Out, '--manifest-path').Count) '1'

    Invoke-Script 'check.ps1' @('a path/with spaces')
    Expect-Contains 'check: arguments with spaces stay one argument' $Out "'a path/with spaces'"

    Invoke-Script 'check.ps1' @('--help')
    Expect-Status 'check --help: exits 0' 0
    Expect-Contains 'check --help: prints usage' $Out 'Usage'
    Expect-NotContains 'check --help: does not run cargo' $Out '--manifest-path'

    # The scripts must not change the environment of the session that runs
    # them, because PowerShell runs a script in the caller's process.
    $probe = Join-Path (New-TempDir) 'probe.ps1'
    # A variable that was unset must be unset again, not empty: cargo fails
    # when RUSTC or CARGO_BUILD_RUSTC is set to an empty string.
    $unset = @('CARGO_BUILD_RUSTC', 'LSAN_OPTIONS', 'RUSTC', 'RUST_LOG', 'PYTHON3')
    Set-Content -Path $probe -Value (@(
        ('foreach ($name in @(''' + ($unset -join "', '") + ''')) { Remove-Item -Path "env:$name" -ErrorAction SilentlyContinue }'),
        '$env:SATELLITE_DRY_RUN = "1"',
        '$before = $env:PATH',
        "& '$(Join-Path $Scripts 'build.ps1')' --use-crown | Out-Null",
        "& '$(Join-Path $Scripts 'doc.ps1')' | Out-Null",
        "& '$(Join-Path $Scripts 'fmt.ps1')' | Out-Null",
        "& '$(Join-Path $Scripts 'lint.ps1')' | Out-Null",
        '"path-same=$($before -eq $env:PATH)"'
    ) + @($unset | ForEach-Object { "`"$_-exists=`$(Test-Path env:$_)`"" }))
    $probeOut = (& $PowerShell -NoProfile -NonInteractive -File $probe 2>$null | Out-String)
    foreach ($name in $unset) {
        Expect-Contains "session: $name is unset again" $probeOut "$name-exists=False"
    }
    Expect-Contains 'session: PATH is restored' $probeOut 'path-same=True'

    # A real run passes on cargo's exit status.
    $failing = New-TempDir
    if ($Sep -eq '\') {
        Set-Content -Path (Join-Path $failing 'cargo.cmd') -Value '@exit /b 3'
    } else {
        Set-Content -Path (Join-Path $failing 'cargo') -Value "#!/bin/sh`nexit 3"
        & chmod +x (Join-Path $failing 'cargo')
    }
    Invoke-Script 'check.ps1' -Real -Env @{ PATH = ($failing + [IO.Path]::PathSeparator + $env:PATH) }
    Expect-Status 'check: exits with cargo''s status' 3

    # --- build.ps1 ----------------------------------------------------------

    Invoke-Script 'build.ps1'
    Expect-Contains 'build: runs cargo build' $Out 'cargo build'
    Expect-Contains 'build: records timings' $Out '--timings'
    Expect-NotContains 'build: dev profile by default' $Out '--release'
    Expect-Contains 'build: says crown is disabled' $Err 'crown disabled'

    Invoke-Script 'build.ps1' @('-r')
    Expect-Contains 'build -r: release profile' $Out '--release'

    Invoke-Script 'build.ps1' @('--profile', 'production')
    Expect-Contains 'build --profile: named profile' $Out '--profile production'

    Invoke-Script 'build.ps1' @('--profile=production')
    Expect-Contains 'build --profile=: named profile' $Out '--profile production'

    Invoke-Script 'build.ps1' @('--use-crown') -Env @{ SATELLITE_PLATFORM = 'linux' }
    Expect-Contains 'build --use-crown: adds the crown feature' $Out "media-gstreamer crown'"
    Expect-Contains 'build --use-crown: says crown is enabled' $Err 'crown enabled'

    Invoke-Script 'build.ps1' @('--use-crown') -Env @{ CARGO_BUILD_RUSTC = 'other' }
    Expect-Status 'build --use-crown: conflicting CARGO_BUILD_RUSTC fails' 1
    Expect-Contains 'build --use-crown: names the variable' $Err 'CARGO_BUILD_RUSTC'
    Expect-NotContains 'build --use-crown: conflict does not run cargo' $Out 'cargo build'

    Invoke-Script 'build.ps1' @('--locked', '-j', '4')
    Expect-Contains 'build: passes other arguments to cargo' $Out '--locked -j 4'

    # --- clippy.ps1 ---------------------------------------------------------

    $ClippyFlags = '--deny=clippy::disallowed_types --warn=clippy::redundant-clone -D warnings'

    Invoke-Script 'clippy.ps1'
    Expect-Contains 'clippy: runs cargo clippy' $Out 'cargo clippy'
    Expect-EndsWith 'clippy: denies warnings' $Out "-- $ClippyFlags"

    Invoke-Script 'clippy.ps1' @('--', '-A', 'clippy::foo')
    Expect-Contains 'clippy --: keeps the caller''s lint flags first' $Out "-- -A clippy::foo $ClippyFlags"
    Expect-Equal 'clippy --: one separator' ([regex]::Matches($Out, ' -- ').Count) '1'

    # --- doc.ps1 and clean.ps1 ----------------------------------------------

    Invoke-Script 'doc.ps1'
    Expect-Contains 'doc: runs cargo doc' $Out 'cargo doc'
    Expect-Contains 'doc: library only' $Out '--lib'
    Expect-Contains 'doc: keeps going' $Out '--keep-going'

    # rustup and cargo find rust-toolchain.toml and .cargo/config.toml from
    # the working directory, so cargo runs from the repository root even when a
    # script is called from somewhere else.
    $cwdDir = New-TempDir
    $cwdBin = Join-Path $cwdDir 'bin'
    $cwdElsewhere = Join-Path $cwdDir 'elsewhere'
    $cwdLog = Join-Path $cwdDir 'log'
    New-Item -ItemType Directory -Path $cwdBin, $cwdElsewhere | Out-Null
    function Add-LoggingCargo([string]$Dir, [string]$Log) {
        if ($Sep -eq '\') {
            Set-Content -Path (Join-Path $Dir 'cargo.cmd') -Value "@echo %CD% %*>> `"$Log`""
        } else {
            Set-Content -Path (Join-Path $Dir 'cargo') -Value "#!/bin/sh`necho `"`$PWD `$*`" >> '$Log'"
            & chmod +x (Join-Path $Dir 'cargo')
        }
    }
    Add-LoggingCargo $cwdBin $cwdLog
    foreach ($name in @('build', 'check', 'clippy', 'doc')) {
        Push-Location $cwdElsewhere
        try {
            Invoke-Script "$name.ps1" -Real -Env @{ PATH = ($cwdBin + [IO.Path]::PathSeparator + $env:PATH); CARGO_TARGET_DIR = (Join-Path $cwdDir 'target') }
        } finally {
            Pop-Location
        }
        $cwdText = ''
        if (Test-Path $cwdLog) { $cwdText = Get-Content -Raw $cwdLog }
        Expect-Contains "${name}: runs cargo from the repository root" $cwdText "$Root $name "
    }

    # doc.ps1 copies the static files, including `.nojekyll`.
    $docBin = New-TempDir
    $docTarget = New-TempDir
    if ($Sep -eq '\') {
        Set-Content -Path (Join-Path $docBin 'cargo.cmd') -Value '@exit /b 0'
    } else {
        Set-Content -Path (Join-Path $docBin 'cargo') -Value "#!/bin/sh`nexit 0"
        & chmod +x (Join-Path $docBin 'cargo')
    }
    Invoke-Script 'doc.ps1' -Real -Env @{ PATH = ($docBin + [IO.Path]::PathSeparator + $env:PATH); CARGO_TARGET_DIR = $docTarget }
    $docDir = Join-Path $docTarget 'doc'
    if ((Test-Path (Join-Path $docDir '.nojekyll')) -and (Test-Path (Join-Path $docDir 'index.html'))) { Pass } else {
        Fail 'doc: copies the static files, including .nojekyll' @("status: $Status", "stderr: $Err")
    }

    Invoke-Script 'clean.ps1'
    Expect-Contains 'clean: runs cargo clean on the workspace' $Out ("cargo clean --manifest-path " + (Join-Path $Root 'Cargo.toml'))

    # --- fmt.ps1 and lint.ps1 -----------------------------------------------

    $RustfmtArgs = '--config unstable_features=true --config binop_separator=Back --config imports_granularity=Module --config group_imports=StdExternalCrate'

    Invoke-Script 'fmt.ps1'
    Expect-Contains 'fmt: formats Rust with the unstable options' $Out "cargo fmt -- $RustfmtArgs"
    Expect-Contains 'fmt: formats TOML' $Out 'taplo fmt'
    Expect-NotContains 'fmt: writes changes' $Out '--check'
    Expect-NotContains 'fmt: only formats workspace members' $Out '--all'
    Expect-NotContains 'fmt: no globs for the old components/ directory' $Out 'components/'

    Invoke-Script 'lint.ps1'
    Expect-Contains 'lint: checks Rust formatting' $Out "cargo fmt -- $RustfmtArgs --check"
    Expect-Contains 'lint: checks TOML formatting' $Out 'taplo fmt --check'
    Expect-Contains 'lint: runs clippy' $Out 'cargo clippy'
    Expect-Contains 'lint: denies warnings' $Out '-D warnings'

    Invoke-Script 'lint.ps1' @('--locked')
    Expect-Contains 'lint: passes arguments to clippy' $Out '--locked -- --deny'

    # All three checks run even when the first one fails, and the failure is
    # reported. Uses a fake `cargo` and `taplo` that log how they were called.
    $fake = New-TempDir
    $log = Join-Path $fake 'log'
    if ($Sep -eq '\') {
        Set-Content -Path (Join-Path $fake 'cargo.cmd') -Value "@echo cargo %* >> `"$log`"`r`n@if `"%1`"==`"fmt`" exit /b 1`r`n@exit /b 0"
        Set-Content -Path (Join-Path $fake 'taplo.cmd') -Value "@echo taplo %* >> `"$log`"`r`n@exit /b 0"
    } else {
        Set-Content -Path (Join-Path $fake 'cargo') -Value "#!/bin/sh`necho `"cargo `$*`" >> '$log'`n[ `"`$1`" != fmt ]"
        Set-Content -Path (Join-Path $fake 'taplo') -Value "#!/bin/sh`necho `"taplo `$*`" >> '$log'"
        & chmod +x (Join-Path $fake 'cargo') (Join-Path $fake 'taplo')
    }
    $pathWithFakes = $fake + [IO.Path]::PathSeparator + $env:PATH
    Invoke-Script 'lint.ps1' -Real -Env @{ PATH = $pathWithFakes }
    $logText = ''
    if (Test-Path $log) { $logText = Get-Content -Raw $log }
    Expect-Status 'lint: fails when rustfmt fails' 1
    Expect-Contains 'lint: ran rustfmt' $logText 'cargo fmt'
    Expect-Contains 'lint: still ran taplo' $logText 'taplo fmt --check'
    # PowerShell expands the globs itself on Linux and macOS, and passes them
    # on unexpanded on Windows. Either way taplo checks the same files.
    $tomlLine = @($logText -split "`n" | Where-Object { $_ -like 'taplo*' }) -join ' '
    if ($tomlLine.Contains('*.toml') -or $tomlLine.Contains('Cargo.toml')) { Pass } else {
        Fail 'lint: passes the TOML files to taplo' @("in: $tomlLine")
    }
    Expect-Contains 'lint: still ran clippy' $logText 'cargo clippy'
    Expect-Contains 'lint: reports the failed step' ($Out + $Err) 'rustfmt: FAILED'
    Expect-Contains 'lint: reports the passing steps' ($Out + $Err) 'clippy: ok'

    # --- test-unit.ps1 ------------------------------------------------------

    Invoke-Script 'test-unit.ps1' @('-p', 'satellite-macros')
    Expect-Contains 'test-unit -p: runs nextest' $Out 'cargo nextest run'
    Expect-Contains 'test-unit -p: self-contained crate keeps its name' $Out '-p satellite-macros '
    Expect-Contains 'test-unit -p: does not stop at the first failure' $Out '--no-fail-fast'
    Expect-NotContains 'test-unit -p: no _tests suffix' $Out 'satellite-macros_tests'
    Expect-NotContains 'test-unit -p: no features' $Out '--features'

    Invoke-Script 'test-unit.ps1' @('-p', 'script')
    Expect-Contains 'test-unit -p: tests/unit crate gets the _tests suffix' $Out '-p script_tests'

    Invoke-Script 'test-unit.ps1' @('-p=script')
    Expect-Contains 'test-unit -p=NAME: tests/unit crate gets the _tests suffix' $Out '-p script_tests'

    Invoke-Script 'test-unit.ps1' @('-pscript')
    Expect-Contains 'test-unit -pNAME: tests/unit crate gets the _tests suffix' $Out '-p script_tests'
    Expect-NotContains 'test-unit -pNAME: only that package' $Out '-p satellite '

    Invoke-Script 'test-unit.ps1'
    Expect-Contains 'test-unit: includes the satellite crate' $Out '-p satellite '
    Expect-Contains 'test-unit: includes self-contained crates' $Out '-p selectors '
    Expect-Contains 'test-unit: includes tests/unit crates' $Out '-p style_tests'
    Expect-Contains 'test-unit: the engine features, for satellite' $Out "--features 'satellite/background_hang_monitor"

    Invoke-Script 'test-unit.ps1' @('--doc', '-p', 'satellite-macros')
    Expect-Contains 'test-unit --doc: runs cargo test --doc' $Out 'cargo test --doc'
    Expect-NotContains 'test-unit --doc: does not use nextest' $Out 'nextest'

    Invoke-Script 'test-unit.ps1' @('--profile', 'checked-release', '--nextest-profile', 'ci')
    Expect-Contains 'test-unit --profile: cargo profile for nextest' $Out '--cargo-profile checked-release'
    Expect-Contains 'test-unit --nextest-profile: nextest profile' $Out '--profile ci'

    Invoke-Script 'test-unit.ps1' @('--profile', 'checked-release', '--doc')
    Expect-Contains 'test-unit --doc --profile: cargo profile' $Out '--profile checked-release'

    Invoke-Script 'test-unit.ps1' @('-r', '-p', 'satellite-macros')
    Expect-Contains 'test-unit -r: release profile' $Out '--release'

    Invoke-Script 'test-unit.ps1' @('-p', 'satellite', '--features', 'foo bar')
    Expect-Contains 'test-unit --features: passes the caller''s features' $Out 'satellite/foo satellite/bar'

    Invoke-Script 'test-unit.ps1' @('-p', 'satellite', '--use-crown')
    Expect-Contains 'test-unit --use-crown: adds the crown feature' $Out 'satellite/crown'

    Invoke-Script 'test-unit.ps1' @('-p', 'satellite-macros', '--features', 'foo')
    Expect-Contains 'test-unit -p without satellite: the caller''s features' $Out '--features foo'
    Expect-NotContains 'test-unit -p without satellite: no engine features' $Out 'bluetooth'

    Invoke-Script 'test-unit.ps1' @('--no-run')
    Expect-NotContains 'test-unit --no-run: no --no-fail-fast' $Out '--no-fail-fast'

    # --- bench.ps1 ----------------------------------------------------------

    Invoke-Script 'bench.ps1' -Env @{ SATELLITE_PLATFORM = 'linux' }
    Expect-Contains 'bench: runs cargo bench' $Out 'cargo bench --manifest-path'
    Expect-Contains 'bench: uses the satellite manifest' $Out $Manifest
    Expect-Contains 'bench: default features' $Out $DefaultFeatures
    Expect-Contains 'bench: does not stop at the first failure' $Out '--no-fail-fast'
    Expect-NotContains 'bench: cargo''s bench profile by default' $Out '--profile'
    Expect-NotContains 'bench: no --release, which cargo bench rejects' $Out '--release'
    Expect-NotContains 'bench: no Criterion arguments by default' $Out ' -- '
    Expect-Contains 'bench: only the bench targets' $Out '--bench * '

    Invoke-Script 'bench.ps1' @('-r')
    Expect-Contains 'bench -r: the release profile, by name' $Out '--profile release'
    Expect-NotContains 'bench -r: no --release' $Out '--release'

    Invoke-Script 'bench.ps1' @('-d')
    Expect-NotContains 'bench -d: still the bench profile' $Out '--profile'

    Invoke-Script 'bench.ps1' @('--profile', 'production')
    Expect-Contains 'bench --profile: the named profile' $Out '--profile production'

    Invoke-Script 'bench.ps1' @('--profile', 'dev')
    Expect-Contains 'bench --profile dev: kept, since it was asked for' $Out '--profile dev'

    Invoke-Script 'bench.ps1' @('--bench', 'layout', '--save-baseline', 'before')
    Expect-Contains 'bench --bench: selects the target' $Out '--bench layout'
    Expect-NotContains 'bench --bench: no other bench targets' $Out '--bench *'
    Expect-EndsWith 'bench --save-baseline: goes to Criterion' $Out.TrimEnd() '--no-fail-fast -- --save-baseline before'

    Invoke-Script 'bench.ps1' @('--baseline=before', '--quick', '--', 'layout/')
    Expect-EndsWith 'bench --baseline=, --quick and a filter: go to Criterion in order' $Out.TrimEnd() '-- --baseline=before --quick layout/'

    Invoke-Script 'bench.ps1' @('--list')
    Expect-EndsWith 'bench --list: goes to Criterion' $Out.TrimEnd() '-- --list'

    Invoke-Script 'bench.ps1' @('--no-run', '--quick')
    Expect-Contains 'bench --no-run: passed to cargo' $Out '--no-run'
    Expect-NotContains 'bench --no-run: no --no-fail-fast' $Out '--no-fail-fast'
    Expect-NotContains 'bench --no-run: no Criterion arguments' $Out '--quick'

    Invoke-Script 'bench.ps1' @('-p', 'satellite-macros', '--quick')
    Expect-Contains 'bench -p: passes the package' $Out '-p satellite-macros'
    Expect-NotContains 'bench -p without satellite: no engine features' $Out '--features'
    # The library's libtest harness rejects --quick, so only bench targets run.
    Expect-Contains 'bench -p --quick: only the bench targets' $Out '--bench * '
    Expect-EndsWith 'bench -p --quick: --quick goes to Criterion' $Out.TrimEnd() '-- --quick'

    foreach ($targets in @('--benches', '--lib', '--all-targets', '--bench=paint')) {
        Invoke-Script 'bench.ps1' @($targets)
        Expect-Contains "bench ${targets}: passed to cargo" $Out " $targets "
        Expect-NotContains "bench ${targets}: the caller's targets only" $Out '--bench *'
    }

    Invoke-Script 'bench.ps1' @('--baseline')
    Expect-Status 'bench --baseline without a name: fails' 1
    Expect-Contains 'bench --baseline without a name: says why' $Err 'needs a baseline name'

    Invoke-Script 'bench.ps1' @('--save-baseline', '--quick')
    Expect-Status 'bench --save-baseline followed by a flag: fails' 1
    Expect-Contains 'bench --save-baseline followed by a flag: says why' $Err 'needs a baseline name'

    Invoke-Script 'bench.ps1' @('--help')
    Expect-Status 'bench --help: exits 0' 0
    Expect-Contains 'bench --help: prints usage' $Out 'Usage: scripts\bench.ps1'
    Expect-NotContains 'bench --help: does not run cargo' $Out '--manifest-path'

    # --- page-errors.ps1 ----------------------------------------------------

    Invoke-Script 'page-errors.ps1' @('https://example.com/') -Env @{ SATELLITE_PLATFORM = 'linux' }
    Expect-Contains 'page-errors: runs the example' $Out 'cargo run --manifest-path'
    Expect-Contains 'page-errors: uses the satellite manifest' $Out $Manifest
    Expect-Contains 'page-errors: default features' $Out $DefaultFeatures
    Expect-EndsWith 'page-errors: the URL goes to the harness' $Out.TrimEnd() '--example page_errors -- https://example.com/'

    Invoke-Script 'page-errors.ps1' @('-r', '--engine', 'spidermonkey', '--wait=5', '--cookies', '/tmp/c.txt', '--json', '--all-messages', '--user-agent', 'A B', '--timeout', '60', '--screenshot', 'out.png', 'https://example.com/')
    Expect-Contains 'page-errors -r: the release profile' $Out '--release'
    Expect-EndsWith 'page-errors: harness options go to the harness, in order' $Out.TrimEnd() "-- --engine spidermonkey --wait=5 --cookies /tmp/c.txt --json --all-messages --user-agent 'A B' --timeout 60 --screenshot out.png https://example.com/"

    Invoke-Script 'page-errors.ps1' @('--locked', 'https://example.com/')
    Expect-Contains 'page-errors: other flags go to cargo' $Out '--locked --example page_errors'

    Invoke-Script 'page-errors.ps1' @('--', '--help')
    Expect-EndsWith 'page-errors: arguments after -- go to the harness' $Out.TrimEnd() 'page_errors -- --help'

    Invoke-Script 'page-errors.ps1' @('--engine')
    Expect-Status 'page-errors --engine without a value: fails' 1
    Expect-Contains 'page-errors --engine without a value: says why' $Err '--engine needs a value'

    Invoke-Script 'page-errors.ps1' @('--help')
    Expect-Status 'page-errors --help: exits 0' 0
    Expect-Contains 'page-errors --help: prints usage' $Out 'Usage: scripts\page-errors.ps1'
    Expect-NotContains 'page-errors --help: does not run cargo' $Out '--manifest-path'

    # --- bootstrap.ps1 ------------------------------------------------------

    # New-FakePath NAME... makes a directory holding fake commands that succeed
    # and print nothing, for use as the whole PATH.
    function New-FakePath([string[]]$Tools) {
        $dir = New-TempDir
        foreach ($tool in $Tools) {
            if ($Sep -eq '\') {
                Set-Content -Path (Join-Path $dir "$tool.cmd") -Value '@exit /b 0'
            } else {
                Set-Content -Path (Join-Path $dir $tool) -Value "#!/bin/sh`nexit 0"
                & chmod +x (Join-Path $dir $tool)
            }
        }
        return $dir
    }

    $winTools = @('winget', 'rustup', 'cargo', 'python')
    $winEnv = @{ SATELLITE_PLATFORM = 'windows'; PATH = (New-FakePath $winTools) }

    Invoke-Script 'bootstrap.ps1' @('--yes') -Env $winEnv
    Expect-Status 'bootstrap windows: succeeds' 0
    Expect-Contains 'bootstrap windows: imports the winget packages' $Out 'winget import'
    Expect-Contains 'bootstrap windows: uses the package list' $Out ([IO.Path]::Combine('scripts', 'packages', 'winget.json'))
    Expect-Contains 'bootstrap windows: --yes disables prompts' $Out '--disable-interactivity'
    Expect-NotContains 'bootstrap windows: does not install MozTools' $Out 'moztools'
    Expect-Contains 'bootstrap windows: installs GStreamer' $Out 'gstreamer-1.0-msvc-x86_64-1.22.8.msi'
    Expect-Contains 'bootstrap windows: installs GStreamer development files' $Out 'gstreamer-1.0-devel-msvc-x86_64-1.22.8.msi'
    Expect-Contains 'bootstrap windows: installs the toolchain' $Out 'rustup toolchain install'
    Expect-Contains 'bootstrap windows: installs the pinned nextest' $Out 'cargo binstall --no-confirm cargo-nextest@0.9.140'
    Expect-Contains 'bootstrap windows: installs crown' $Out ('cargo install --path ' + [IO.Path]::Combine($Root, 'support', 'crown'))

    Invoke-Script 'bootstrap.ps1' @() -Env $winEnv
    Expect-Status 'bootstrap windows: needs --yes without a terminal' 1
    Expect-Contains 'bootstrap windows: names the --yes flag' $Err '--yes'
    Expect-NotContains 'bootstrap windows: installs nothing unconfirmed' $Out 'winget import'

    Invoke-Script 'bootstrap.ps1' @('--yes') -Env @{ SATELLITE_PLATFORM = 'linux'; PATH = (New-FakePath @('cargo', 'python3')) }
    Expect-Status 'bootstrap linux: platform packages are not handled here' 1
    Expect-Contains 'bootstrap linux: points at bootstrap.sh' $Err 'bootstrap.sh'

    Invoke-Script 'bootstrap.ps1' @('--yes', '--skip-platform', '--skip-lints', '--skip-nextest') -Env $winEnv
    Expect-Status 'bootstrap --skip-*: succeeds' 0
    Expect-NotContains 'bootstrap --skip-platform: no winget' $Out 'winget'
    Expect-NotContains 'bootstrap --skip-lints: no taplo' $Out 'taplo'
    Expect-NotContains 'bootstrap --skip-lints: no crown' $Out 'crown'
    Expect-NotContains 'bootstrap --skip-nextest: no nextest' $Out 'nextest'

    Invoke-Script 'bootstrap.ps1' @('--yes', '--skip-platform') -Env @{ SATELLITE_PLATFORM = 'windows'; PATH = (New-FakePath @('rustup', 'cargo', 'python', 'cargo-binstall', 'cargo-nextest', 'taplo')) }
    Expect-NotContains 'bootstrap: keeps an installed cargo-binstall' $Out 'cargo-binstall@'
    Expect-NotContains 'bootstrap: keeps an installed nextest' $Out 'cargo-nextest'
    Expect-NotContains 'bootstrap: keeps an installed taplo' $Out 'taplo-cli'

    # crown is installed from the repository root, so that it is built with
    # the pinned toolchain, which has rustc-dev.
    $crownBin = New-FakePath @('rustup', 'python')
    $crownLog = Join-Path $crownBin 'log'
    Add-LoggingCargo $crownBin $crownLog
    Push-Location $crownBin
    try {
        Invoke-Script 'bootstrap.ps1' @('--yes', '--skip-platform', '--skip-nextest') -Real -Env @{ SATELLITE_PLATFORM = 'windows'; PATH = $crownBin; PYTHON3 = $null }
    } finally {
        Pop-Location
    }
    $crownText = ''
    if (Test-Path $crownLog) { $crownText = Get-Content -Raw $crownLog }
    Expect-Contains 'bootstrap: installs crown from the repository root' $crownText "$Root install --path $([IO.Path]::Combine($Root, 'support', 'crown'))"

    Invoke-Script 'bootstrap.ps1' @('--yes', '--skip-platform') -Env @{ SATELLITE_PLATFORM = 'windows'; PATH = (New-FakePath @('rustup', 'cargo')) }
    Expect-Status 'bootstrap: fails without Python' 1
    Expect-Contains 'bootstrap: explains why Python is needed' $Err 'required at build time'

    # Windows has a `python3.exe` that only opens the Microsoft Store. A
    # `python3` that doesn't run doesn't count.
    $storeStub = New-FakePath @('rustup', 'cargo')
    if ($Sep -eq '\') {
        Set-Content -Path (Join-Path $storeStub 'python3.cmd') -Value '@exit /b 9009'
    } else {
        Set-Content -Path (Join-Path $storeStub 'python3') -Value "#!/bin/sh`nexit 9009"
        & chmod +x (Join-Path $storeStub 'python3')
    }
    Invoke-Script 'bootstrap.ps1' @('--yes', '--skip-platform') -Env @{ SATELLITE_PLATFORM = 'windows'; PATH = $storeStub }
    Expect-Status 'bootstrap: a python3 that does not run is not Python' 1

    # A fake Python 3.9: it runs, but fails the version test, which is run
    # with -c.
    function Add-OldPython([string]$Dir, [string]$Name) {
        if ($Sep -eq '\') {
            Set-Content -Path (Join-Path $Dir "$Name.cmd") -Value @('@if "%1"=="-c" exit /b 1', '@echo Python 3.9.6')
        } else {
            Set-Content -Path (Join-Path $Dir $Name) -Value "#!/bin/sh`nif [ `"`$1`" = -c ]; then exit 1; fi`necho Python 3.9.6"
            & chmod +x (Join-Path $Dir $Name)
        }
    }
    $oldPy = New-FakePath @('rustup', 'cargo')
    Add-OldPython $oldPy 'python3'
    Add-OldPython $oldPy 'python'
    Invoke-Script 'bootstrap.ps1' @('--yes', '--skip-platform') -Env @{ SATELLITE_PLATFORM = 'windows'; PATH = $oldPy; PYTHON3 = $null }
    Expect-Status 'bootstrap: fails with Python older than 3.10' 1
    Expect-Contains 'bootstrap: asks for Python 3.10 or newer' $Err '3.10 or newer'
    Expect-Contains 'bootstrap: says which Python is too old' $Err 'Python 3.9.6'
    Expect-NotContains 'bootstrap: checks Python before installing the toolchain' $Out 'rustup'

    $goodPy = New-FakePath @('my-python')
    Invoke-Script 'bootstrap.ps1' @('--yes', '--skip-platform') -Env @{ SATELLITE_PLATFORM = 'windows'; PATH = $oldPy; PYTHON3 = (Join-Path $goodPy 'my-python') }
    Expect-Status 'bootstrap: uses the Python that PYTHON3 names' 0

    # When `python3` doesn't run but `python` does, the build uses `python`.
    $pyBin = New-TempDir
    $pyLog = Join-Path $pyBin 'log'
    if ($Sep -eq '\') {
        Set-Content -Path (Join-Path $pyBin 'python3.cmd') -Value '@exit /b 9009'
        Set-Content -Path (Join-Path $pyBin 'python.cmd') -Value '@exit /b 0'
        Set-Content -Path (Join-Path $pyBin 'cargo.cmd') -Value "@echo PYTHON3=%PYTHON3%>> `"$pyLog`""
    } else {
        Set-Content -Path (Join-Path $pyBin 'python3') -Value "#!/bin/sh`nexit 9009"
        Set-Content -Path (Join-Path $pyBin 'python') -Value "#!/bin/sh`nexit 0"
        Set-Content -Path (Join-Path $pyBin 'cargo') -Value "#!/bin/sh`necho `"PYTHON3=`$PYTHON3`" >> '$pyLog'"
        & chmod +x (Join-Path $pyBin 'python3') (Join-Path $pyBin 'python') (Join-Path $pyBin 'cargo')
    }
    Invoke-Script 'check.ps1' @('-p', 'satellite-macros') -Real -Env @{ PATH = $pyBin; PYTHON3 = $null }
    $pyText = ''
    if (Test-Path $pyLog) { $pyText = Get-Content -Raw $pyLog }
    Expect-Contains 'check: uses python when python3 does not run' $pyText 'PYTHON3=python'

    # When `python3` is too old but `python` is new enough, the build uses `python`.
    Remove-Item -Force (Join-Path $pyBin ('python3' + $(if ($Sep -eq '\') { '.cmd' } else { '' })))
    Add-OldPython $pyBin 'python3'
    Remove-Item -Force -ErrorAction SilentlyContinue $pyLog
    Invoke-Script 'check.ps1' @('-p', 'satellite-macros') -Real -Env @{ PATH = $pyBin; PYTHON3 = $null }
    $pyText = ''
    if (Test-Path $pyLog) { $pyText = Get-Content -Raw $pyLog }
    Expect-Contains 'check: uses python when python3 is too old' $pyText 'PYTHON3=python'

    # On Windows, Stylo runs python.exe and build.rs falls back to `python`, so
    # PYTHON3 is left alone. Setting it would make cargo rerun the bindings
    # generator whenever the build alternates with plain cargo or rust-analyzer.
    Remove-Item -Force -ErrorAction SilentlyContinue $pyLog
    Invoke-Script 'check.ps1' @('-p', 'satellite-macros') -Real -Env @{ PATH = $pyBin; PYTHON3 = $null; SATELLITE_PLATFORM = 'windows' }
    $pyText = ''
    if (Test-Path $pyLog) { $pyText = Get-Content -Raw $pyLog }
    Expect-Contains 'check on Windows: runs cargo' $pyText 'PYTHON3='
    Expect-NotContains 'check on Windows: leaves PYTHON3 unset' $pyText 'PYTHON3=python'

    # --- fuzz.ps1 -----------------------------------------------------------

    $Fuzz = Join-Path $Root 'fuzz'

    Invoke-Script 'fuzz.ps1' @('list')
    Expect-Status 'fuzz list: succeeds' 0
    Expect-Contains 'fuzz list: lists the url target' $Out 'url_parse'
    Expect-Contains 'fuzz list: lists the webvtt target' $Out 'webvtt_parse'
    Expect-Contains 'fuzz list: lists the xpath target' $Out 'xpath_parse'

    $corpus = [IO.Path]::Combine($Fuzz, 'corpus', 'url_parse')
    $seeds = [IO.Path]::Combine($Fuzz, 'seeds', 'url_parse')
    Invoke-Script 'fuzz.ps1' @('run', 'url_parse')
    Expect-Status 'fuzz run: succeeds' 0
    Expect-Contains 'fuzz run: runs cargo-fuzz on nightly' $Out "cargo +nightly fuzz run --fuzz-dir $Fuzz"
    Expect-Contains 'fuzz run: AddressSanitizer by default' $Out '--sanitizer address'
    Expect-Contains 'fuzz run: debug assertions by default' $Out '--debug-assertions'
    # A cargo-fuzz built for musl (cargo-binstall's) defaults to the musl target,
    # which links libc statically, and the sanitizers refuse that.
    $fuzzHost = ((& rustc -vV) | Where-Object { $_ -like 'host: *' }) -replace '^host: ', ''
    Expect-Contains 'fuzz run: builds for the host target' $Out "--target $fuzzHost"
    Expect-Contains 'fuzz run: writes to the corpus, reads the seeds' $Out "url_parse $corpus $seeds --"
    Expect-Contains 'fuzz run: default libFuzzer flags' $Out '-- -timeout=10 -rss_limit_mb=4096 -malloc_limit_mb=4096'
    Expect-Contains 'fuzz run: the target''s dictionary' $Out ('-dict=' + [IO.Path]::Combine($Fuzz, 'dictionaries', 'url_parse.dict'))
    Expect-Contains 'fuzz run: the target''s options file' $Out '-max_len=2048'
    Expect-NotContains 'fuzz run: no time limit by default' $Out '-max_total_time'
    Expect-NotContains 'fuzz run: no comments from the options file' $Out '#'

    Invoke-Script 'fuzz.ps1' @('run', 'url_parse', '--time', '30', '-j', '4', '--', '-max_len=10', '-runs=5')
    Expect-Contains 'fuzz run --time: sets the time limit' $Out '-max_total_time=30'
    Expect-Contains 'fuzz run -j: passes the jobs' $Out '--jobs 4 url_parse'
    Expect-EndsWith 'fuzz run --: the caller''s flags come last' $Out '-max_len=2048 -max_total_time=30 -max_len=10 -runs=5'

    Invoke-Script 'fuzz.ps1' @('run', 'url_parse', '--sanitizer', 'none', '--no-debug-assertions')
    Expect-Contains 'fuzz run --sanitizer: passes the sanitizer' $Out '--sanitizer none'
    Expect-Contains 'fuzz run --no-debug-assertions: asks for --release' $Out '--sanitizer none --release url_parse'
    Expect-NotContains 'fuzz run --no-debug-assertions: no debug assertions' $Out '--debug-assertions'

    Invoke-Script 'fuzz.ps1' @('build') -Env @{ SATELLITE_FUZZ_TOOLCHAIN = 'nightly-2026-01-01' }
    Expect-Contains 'fuzz SATELLITE_FUZZ_TOOLCHAIN: picks the toolchain' $Out 'cargo +nightly-2026-01-01 fuzz build'
    Expect-Equal 'fuzz build: builds every target at once' ([regex]::Matches($Out, 'fuzz build').Count) '1'

    Invoke-Script 'fuzz.ps1' @('build', 'url_parse', 'xpath_parse')
    Expect-Equal 'fuzz build TARGET...: builds each named target' ([regex]::Matches($Out, 'fuzz build').Count) '2'

    Invoke-Script 'fuzz.ps1' @('smoke')
    Expect-Status 'fuzz smoke: succeeds' 0
    Expect-Equal 'fuzz smoke: runs every target' ([regex]::Matches($Out, 'fuzz run').Count) '3'
    Expect-Equal 'fuzz smoke: 60 seconds each by default' ([regex]::Matches($Out, '-max_total_time=60').Count) '3'

    Invoke-Script 'fuzz.ps1' @('smoke', '--time=5', 'webvtt_parse')
    Expect-Equal 'fuzz smoke TARGET: runs only that target' ([regex]::Matches($Out, 'fuzz run').Count) '1'
    Expect-Contains 'fuzz smoke --time: sets the time' $Out '-max_total_time=5'

    Invoke-Script 'fuzz.ps1' @('cmin', 'xpath_parse')
    Expect-Contains 'fuzz cmin: minimizes the corpus' $Out ("fuzz cmin --fuzz-dir $Fuzz --target $fuzzHost --sanitizer address --debug-assertions xpath_parse " + [IO.Path]::Combine($Fuzz, 'corpus', 'xpath_parse') + ' --')
    Expect-NotContains 'fuzz cmin: leaves the seeds alone' $Out 'seeds'

    Invoke-Script 'fuzz.ps1' @('tmin', 'url_parse', 'crash-input')
    Expect-EndsWith 'fuzz tmin: passes the input' $Out 'url_parse crash-input'

    Invoke-Script 'fuzz.ps1' @('coverage', 'url_parse')
    Expect-Contains 'fuzz coverage: covers the corpus and seeds' $Out "url_parse $corpus $seeds"
    Expect-NotContains 'fuzz coverage: no sanitizer' $Out '--sanitizer'

    Invoke-Script 'fuzz.ps1' @('run', 'nope')
    Expect-Status 'fuzz run: fails for an unknown target' 1
    Expect-Contains 'fuzz run: names the unknown target' $Err 'no fuzz target named `nope`'

    Invoke-Script 'fuzz.ps1' @('run')
    Expect-Status 'fuzz run: needs a target' 1

    Invoke-Script 'fuzz.ps1' @('tmin', 'url_parse')
    Expect-Status 'fuzz tmin: needs an input' 1

    Invoke-Script 'fuzz.ps1' @('run', 'url_parse', '--time', 'soon')
    Expect-Status 'fuzz --time: needs a number' 1

    Invoke-Script 'fuzz.ps1' @('run', 'url_parse', '-s', 'bogus')
    Expect-Status 'fuzz --sanitizer: rejects an unknown sanitizer' 1

    Invoke-Script 'fuzz.ps1' @('run', 'url_parse', '--frob')
    Expect-Status 'fuzz: rejects an unknown option' 1
    Expect-Contains 'fuzz: says libFuzzer flags go after --' $Err 'after --'

    Invoke-Script 'fuzz.ps1' @('frob')
    Expect-Status 'fuzz: rejects an unknown command' 1

    Invoke-Script 'fuzz.ps1'
    Expect-Status 'fuzz: fails without a command' 1
    Expect-Contains 'fuzz: prints the usage without a command' $Err 'Usage: scripts\fuzz.ps1'

    Invoke-Script 'fuzz.ps1' @('--help')
    Expect-Status 'fuzz --help: succeeds' 0
    Expect-Contains 'fuzz --help: lists the commands' $Out 'smoke [TARGET...]'

    Invoke-Script 'fuzz.ps1' @('build') -Real -Env @{ PATH = (New-TempDir) }
    Expect-Status 'fuzz: fails without cargo-fuzz' 1
    Expect-Contains 'fuzz: says how to install cargo-fuzz' $Err 'cargo +nightly install cargo-fuzz'

    # --- The PowerShell and bash scripts agree ------------------------------

    if (Get-Command bash -ErrorAction SilentlyContinue) {
        $env:SATELLITE_DRY_RUN = '1'
        try {
            $bashCheck = (& bash (Join-Path $Scripts 'check.sh') 2>$null | Out-String)
            $bashLint = (& bash (Join-Path $Scripts 'lint.sh') 2>$null | Out-String)
            $bashUnit = (& bash (Join-Path $Scripts 'test-unit.sh') 2>$null | Out-String)
        } finally {
            $env:SATELLITE_DRY_RUN = $null
        }
        $features = [regex]::Match($bashCheck, '--features ((?:\\ |\S)+)').Groups[1].Value -replace '\\ ', ' '
        Invoke-Script 'check.ps1' -Env @{ SATELLITE_PLATFORM = 'linux' }
        Expect-Contains 'parity: same default features as check.sh' $Out "--features '$features'"

        $rustfmt = [regex]::Match($bashLint, 'cargo fmt -- (.*) --check').Groups[1].Value
        Invoke-Script 'lint.ps1'
        Expect-Contains 'parity: same rustfmt options as lint.sh' $Out "cargo fmt -- $rustfmt --check"

        $bashCrates = @([regex]::Matches($bashUnit, '-p (\S+)') | ForEach-Object { $_.Groups[1].Value } | Sort-Object)
        Invoke-Script 'test-unit.ps1'
        $psCrates = @([regex]::Matches($Out, '-p (\S+)') | ForEach-Object { $_.Groups[1].Value } | Sort-Object)
        Expect-Equal 'parity: same unit test crates as test-unit.sh' ($psCrates -join ' ') ($bashCrates -join ' ')

        # The libFuzzer flags and the cargo-fuzz options are the same.
        $env:SATELLITE_DRY_RUN = '1'
        try {
            $bashFuzz = (& bash (Join-Path $Scripts 'fuzz.sh') run url_parse --time 5 2>$null | Out-String)
        } finally {
            $env:SATELLITE_DRY_RUN = $null
        }
        Invoke-Script 'fuzz.ps1' @('run', 'url_parse', '--time', '5')
        $bashFlags = [regex]::Match($bashFuzz, ' -- (.*)').Groups[1].Value.Trim()
        $psFlags = [regex]::Match($Out, ' -- (.*)').Groups[1].Value.Trim()
        Expect-Equal 'parity: same libFuzzer flags as fuzz.sh' $psFlags $bashFlags
        $bashOptions = [regex]::Match($bashFuzz, 'fuzz run (.*?) url_parse ').Groups[1].Value
        $psOptions = [regex]::Match($Out, 'fuzz run (.*?) url_parse ').Groups[1].Value
        Expect-Equal 'parity: same cargo-fuzz options as fuzz.sh' $psOptions $bashOptions
        # The two versions send the same options to the harness.
        $env:SATELLITE_DRY_RUN = '1'
        try {
            $bashPageErrors = (& bash (Join-Path $Scripts 'page-errors.sh') --engine spidermonkey --wait=5 --json --locked https://example.com/ 2>$null | Out-String)
        } finally {
            $env:SATELLITE_DRY_RUN = $null
        }
        Invoke-Script 'page-errors.ps1' @('--engine', 'spidermonkey', '--wait=5', '--json', '--locked', 'https://example.com/')
        $bashHarness = [regex]::Match($bashPageErrors, 'page_errors -- (.*)').Groups[1].Value.Trim()
        $psHarness = [regex]::Match($Out, 'page_errors -- (.*)').Groups[1].Value.Trim()
        Expect-Equal 'parity: same harness options as page-errors.sh' $psHarness $bashHarness
    } else {
        Write-Output 'Skipping the bash parity tests: bash not found.'
    }
} finally {
    foreach ($dir in $TempDirs) { Remove-Item -Recurse -Force -Path $dir -ErrorAction SilentlyContinue }
}

Write-Output "$($script:Passed) passed, $($script:Failed) failed"
if ($script:Failed -ne 0) { exit 1 }
