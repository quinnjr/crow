# Copyright (c) 2026 Joseph Quinn
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Shared setup for the PowerShell scripts in `scripts/`. Dot-source this file,
# don't run it. It is the PowerShell version of `lib/env.sh`, and the two must
# agree: `scripts/tests/run.ps1` checks that they do.
#
# It finds the repository root, parses the flags the scripts have in common,
# and runs cargo with the manifest path and the feature set that the `satellite`
# crate is built, linted and tested with.
#
# Set `SATELLITE_DRY_RUN=1` to print the commands instead of running them.
# Set `SATELLITE_PLATFORM` to `windows`, `macos` or `linux` to override the
# detected system; the tests use this.
#
# The scripts are written for Windows PowerShell 5.1 and PowerShell 7. So far
# they have only been run with PowerShell 7 on Linux, not on Windows.

Set-StrictMode -Version 3
$ErrorActionPreference = 'Stop'

$SatelliteRoot = (Resolve-Path ([IO.Path]::Combine($PSScriptRoot, '..', '..'))).Path

# The engine features that an embedder like servoshell turns on. Without them
# a large part of the engine is not built, linted or tested. Keep in sync with
# lib/env.sh.
$SatelliteDefaultFeatures = @(
    'background_hang_monitor',
    'bluetooth',
    'default_web_features',
    'gamepad',
    'testbinding',
    'media-gstreamer'
)

# The code style depends on several `rustfmt` options that are unstable. Stable
# `rustfmt` still accepts them when they are given on the command line. Keep in
# sync with lib/env.sh.
$SatelliteRustfmtArgs = @(
    '--config', 'unstable_features=true',
    '--config', 'binop_separator=Back',
    '--config', 'imports_granularity=Module',
    '--config', 'group_imports=StdExternalCrate'
)

# The TOML files that `taplo` formats, relative to the repository root. Keep in
# sync with lib/env.sh.
$SatelliteTomlGlobs = @(
    '*.toml',
    '.cargo/*.toml',
    'fuzz/*.toml',
    'chrome/*.toml',
    'src/*/*.toml',
    'src/*/*/*.toml',
    'src/media/backends/*/*.toml',
    'src/media/*/*/*/*.toml',
    'support/*/*.toml',
    'tests/unit/*/*.toml'
)

$SatelliteProfileArgs = @()
$SatelliteFeatureArgs = @()
# The features the caller asked for, without the default ones or `crown`, for
# packages other than `satellite`, which may not have the engine features.
$SatelliteExtraFeatures = @()
# Every feature for the `satellite` crate: the defaults, the caller's, and `crown`.
$SatelliteEngineFeatures = @()
# The packages given with -p or --package.
$SatellitePackages = @()
$SatelliteCargoArgs = @()
$SatelliteProfileName = 'dev'
$SatelliteHasPackage = $false
$SatelliteUseCrown = $false

# The original values of the environment variables a script changes, so that
# Restore-SatelliteEnv can put them back. A script run from an interactive session
# shares that session's environment.
$SatelliteSavedEnv = @{}

$SatelliteCommonUsage = @'
Common options:
  -d, --dev            Build with the dev profile (the default)
  -r, --release        Build with the release profile
      --profile NAME   Build with the named cargo profile
      --features LIST  Space-separated features to add to the default set
      --no-media       Leave out the media-gstreamer feature
      --use-crown      Compile with the crown lint plugin (support/crown)
  -p, --package NAME   Work on one package. The features go to the satellite crate
                       (as satellite/FEATURE, unless FEATURE names its crate) only
                       if it is one of the packages
  -h, --help           Show this help

Anything else is passed to cargo. In a PowerShell session, quote a bare '--'
(as '--'), or PowerShell removes it. Cargo runs from the repository root, so
that it uses the pinned toolchain and .cargo/config.toml; relative paths in its
arguments are relative to the root. Set SATELLITE_DRY_RUN=1 to print the commands
instead of running them.
'@

function Get-SatellitePlatform {
    if ($env:SATELLITE_PLATFORM) { return $env:SATELLITE_PLATFORM }
    if ($PSVersionTable.PSEdition -eq 'Desktop') { return 'windows' }
    if ($IsWindows) { return 'windows' }
    if ($IsMacOS) { return 'macos' }
    return 'linux'
}

function Test-SatelliteDryRun {
    return ($env:SATELLITE_DRY_RUN -eq '1')
}

function Write-SatelliteMessage([string]$Message) {
    [Console]::Error.WriteLine($Message)
}

# Stop-Satellite prints an error and exits the calling script with status 1.
function Stop-Satellite([string]$Message) {
    Write-SatelliteMessage "error: $Message"
    Restore-SatelliteEnv
    exit 1
}

# Set-SatelliteEnv NAME VALUE sets an environment variable for this script only.
function Set-SatelliteEnv([string]$Name, [string]$Value) {
    if (-not $script:SatelliteSavedEnv.ContainsKey($Name)) {
        $script:SatelliteSavedEnv[$Name] = [Environment]::GetEnvironmentVariable($Name)
    }
    Set-Item -Path "env:$Name" -Value $Value
}

# Restore-SatelliteEnv puts back the environment variables that Set-SatelliteEnv changed.
# Every script calls it in a `finally` block. A variable that was not set
# before is removed: [Environment]::SetEnvironmentVariable would leave it set
# to an empty string, and cargo fails when RUSTC is empty.
function Restore-SatelliteEnv {
    foreach ($name in @($script:SatelliteSavedEnv.Keys)) {
        $value = $script:SatelliteSavedEnv[$name]
        if ($null -eq $value) {
            Remove-Item -Path "env:$name" -ErrorAction SilentlyContinue
        } else {
            Set-Item -Path "env:$name" -Value $value
        }
    }
    $script:SatelliteSavedEnv = @{}
}

function Test-SatelliteCommand([string]$Name) {
    return [bool](Get-Command $Name -CommandType Application -ErrorAction SilentlyContinue)
}

# Write-SatelliteUsage prints the calling script's usage text and the common options.
function Write-SatelliteUsage([string]$Usage) {
    Write-Output $Usage
    Write-Output ''
    Write-Output $SatelliteCommonUsage
}

# ConvertTo-SatelliteQuoted quotes an argument for printing, the way PowerShell
# would need it typed.
function ConvertTo-SatelliteQuoted([string]$Argument) {
    if ($Argument -eq '') { return "''" }
    # `@` and `#` are only special at the start of a word.
    if ($Argument -match "[\s'`"`$;&|<>(){},``]" -or $Argument -match '^[@#]') {
        return "'" + $Argument.Replace("'", "''") + "'"
    }
    return $Argument
}

# Test-SatellitePython NAME tells whether NAME is a Python that runs and is new
# enough for the build: 3.10 or newer, as in src/script_bindings/build.rs.
# On Windows, `python3.exe` may be a placeholder that only opens the Microsoft
# Store, and it fails this test.
function Test-SatellitePython([string]$Name) {
    if (-not (Test-SatelliteCommand $Name)) { return $false }
    $ErrorActionPreference = 'Continue'
    & $Name -c 'import sys; sys.exit(sys.version_info < (3, 10))' *> $null
    return ($LASTEXITCODE -eq 0)
}

# Invoke-SatelliteCommand COMMAND ARGS... runs a program. Its exit status is in
# $LASTEXITCODE afterwards. With SATELLITE_DRY_RUN=1 it prints the command on one
# line instead, and sets $LASTEXITCODE to 0.
#
# Don't capture this function's output: the program's output goes through it.
function Invoke-SatelliteCommand([string]$Command, [string[]]$Arguments = @()) {
    if (Test-SatelliteDryRun) {
        $quoted = @($Command) + @($Arguments | ForEach-Object { ConvertTo-SatelliteQuoted $_ })
        Write-Output ($quoted -join ' ')
        $global:LASTEXITCODE = 0
        return
    }
    # In Windows PowerShell 5.1, a program's output on stderr becomes an error
    # when stderr is redirected, and with 'Stop' that error would end the
    # script. Only the exit status decides whether the program failed.
    $ErrorActionPreference = 'Continue'
    & $Command @Arguments
}

# Invoke-SatelliteStep DESCRIPTION ACTION runs a PowerShell action, such as a
# download. With SATELLITE_DRY_RUN=1 it prints the description instead.
function Invoke-SatelliteStep([string]$Description, [scriptblock]$Action) {
    if (Test-SatelliteDryRun) {
        Write-Output $Description
        return
    }
    & $Action
}

# ConvertFrom-SatelliteArgs ARGS reads the common flags. It fills SatelliteProfileArgs,
# SatelliteFeatureArgs, SatelliteExtraFeatures, SatelliteEngineFeatures, SatellitePackages and
# SatelliteCargoArgs, and sets SatelliteProfileName, SatelliteHasPackage and SatelliteUseCrown.
function ConvertFrom-SatelliteArgs([string[]]$Arguments, [string]$Usage) {
    $media = $true
    $extraFeatures = @()
    $features = @()
    $script:SatelliteProfileArgs = @()
    $script:SatelliteFeatureArgs = @()
    $script:SatelliteExtraFeatures = @()
    $script:SatelliteEngineFeatures = @()
    $script:SatellitePackages = @()
    $script:SatelliteCargoArgs = @()
    $script:SatelliteProfileName = 'dev'
    $script:SatelliteHasPackage = $false
    $script:SatelliteUseCrown = $false

    $i = 0
    while ($i -lt $Arguments.Count) {
        $arg = $Arguments[$i]
        switch -CaseSensitive -Regex ($arg) {
            '^(-h|--help)$' {
                Write-SatelliteUsage $Usage
                Restore-SatelliteEnv
                exit 0
            }
            '^(-d|--dev)$' {
                $script:SatelliteProfileName = 'dev'
                $script:SatelliteProfileArgs = @()
                break
            }
            '^(-r|--release)$' {
                $script:SatelliteProfileName = 'release'
                $script:SatelliteProfileArgs = @('--release')
                break
            }
            '^--profile$' {
                if ($i + 1 -ge $Arguments.Count) { Stop-Satellite '--profile needs a profile name' }
                $i++
                $script:SatelliteProfileName = $Arguments[$i]
                $script:SatelliteProfileArgs = @('--profile', $Arguments[$i])
                break
            }
            '^--profile=' {
                $script:SatelliteProfileName = $arg.Substring('--profile='.Length)
                $script:SatelliteProfileArgs = @('--profile', $script:SatelliteProfileName)
                break
            }
            '^--features$' {
                if ($i + 1 -ge $Arguments.Count) { Stop-Satellite '--features needs a list of features' }
                $i++
                $extraFeatures += @($Arguments[$i] -split '\s+' | Where-Object { $_ })
                break
            }
            '^--features=' {
                $extraFeatures += @($arg.Substring('--features='.Length) -split '\s+' | Where-Object { $_ })
                break
            }
            '^--no-media$' {
                $media = $false
                break
            }
            '^--use-crown$' {
                $script:SatelliteUseCrown = $true
                break
            }
            '^(-p|--package)$' {
                if ($i + 1 -ge $Arguments.Count) { Stop-Satellite "$arg needs a package name" }
                $script:SatelliteHasPackage = $true
                $script:SatellitePackages += $Arguments[$i + 1]
                $script:SatelliteCargoArgs += @($arg, $Arguments[$i + 1])
                $i++
                break
            }
            '^--package=' {
                $script:SatelliteHasPackage = $true
                $script:SatellitePackages += $arg.Substring('--package='.Length)
                $script:SatelliteCargoArgs += @($arg)
                break
            }
            '^-p.' {
                # Cargo also takes the package joined to the flag, as -pNAME or
                # -p=NAME. Pass it on as `-p NAME`, the form the other scripts read.
                $package = $arg.Substring(2)
                if ($package.StartsWith('=')) { $package = $package.Substring(1) }
                $script:SatelliteHasPackage = $true
                $script:SatellitePackages += $package
                $script:SatelliteCargoArgs += @('-p', $package)
                break
            }
            '^--$' {
                $script:SatelliteCargoArgs += @($Arguments[$i..($Arguments.Count - 1)])
                $i = $Arguments.Count
                break
            }
            default {
                $script:SatelliteCargoArgs += @($arg)
            }
        }
        $i++
    }

    $engine = @()
    foreach ($feature in $SatelliteDefaultFeatures) {
        if ($feature -eq 'media-gstreamer' -and -not $media) { continue }
        $engine += $feature
    }
    # Windows has no WGL-based GL context in this build.
    if ((Get-SatellitePlatform) -eq 'windows') { $engine += 'no-wgl' }
    $engine += $extraFeatures
    $script:SatelliteExtraFeatures = @($extraFeatures)

    if ($script:SatelliteUseCrown) {
        $current = $env:CARGO_BUILD_RUSTC
        if ($current -and $current -ne 'crown') {
            Stop-Satellite ("--use-crown was given, but CARGO_BUILD_RUSTC is already set to ``$current``. " +
                'Use only one of them.')
        }
        Set-SatelliteEnv 'CARGO_BUILD_RUSTC' 'crown'
        # Changing the compiler does not make cargo rebuild, so a feature is
        # used to invalidate its caches and lint again.
        # See https://github.com/servo/servo/issues/35072#issuecomment-2600749483
        $engine += 'crown'
    }
    $script:SatelliteEngineFeatures = @($engine)

    # With -p, features can only be given for the `satellite` crate, as
    # satellite/<feature>, and only when it is one of the packages. Other packages
    # may not have the engine features or `crown`, so they get only the
    # caller's, as with mach. --use-crown still compiles them with crown.
    if (-not $script:SatelliteHasPackage) {
        $features = $engine
    } elseif ($script:SatellitePackages -contains 'satellite') {
        # A feature that already names its crate, like stylo/foo, is
        # passed as it is.
        $features = @($engine | ForEach-Object { if ($_ -like '*/*') { $_ } else { "satellite/$_" } })
    } else {
        $features = $script:SatelliteExtraFeatures
    }

    if ($features.Count -gt 0) {
        $script:SatelliteFeatureArgs = @('--features', ($features -join ' '))
    }
}

function Get-SatelliteTargetDir {
    if ($env:CARGO_TARGET_DIR) { return $env:CARGO_TARGET_DIR }
    return (Join-Path $SatelliteRoot 'target')
}

# Get-SatelliteGStreamerArch gives the name GStreamer's Windows packages use for
# this machine's architecture.
function Get-SatelliteGStreamerArch {
    switch ($env:PROCESSOR_ARCHITECTURE) {
        'ARM64' { return 'ARM64' }
        'x86' { return 'X86' }
        default { return 'X86_64' }
    }
}

# Get-SatelliteWindowsGStreamerRoot finds GStreamer on Windows, or returns $null.
# The copy that bootstrap.ps1 installs comes first.
function Get-SatelliteWindowsGStreamerRoot {
    $arch = Get-SatelliteGStreamerArch
    $candidates = @(
        [IO.Path]::Combine((Get-SatelliteTargetDir), 'dependencies', 'gstreamer', '1.0', "msvc_$arch"),
        [Environment]::GetEnvironmentVariable("GSTREAMER_1_0_ROOT_MSVC_$arch"),
        "C:\gstreamer\1.0\msvc_$arch"
    )
    foreach ($root in $candidates) {
        if ($root -and (Test-Path ([IO.Path]::Combine($root, 'bin', 'ffi-7.dll')))) {
            return $root
        }
    }
    return $null
}

# Initialize-SatelliteEnv sets the environment that builds and tests need, for this
# script only.
function Initialize-SatelliteEnv {
    $sep = [IO.Path]::PathSeparator
    $platform = Get-SatellitePlatform

    # Suppress known false positives when sanitizing for memory leaks.
    $suppressions = [IO.Path]::Combine($SatelliteRoot, 'support', 'suppressed_leaks_for_asan.txt')
    Set-SatelliteEnv 'LSAN_OPTIONS' "$($env:LSAN_OPTIONS):suppressions=$suppressions"

    # Outside Windows, Stylo's build script runs `python3` unless PYTHON3 names
    # another Python, so point it at `python` when that is the only one. On
    # Windows, Stylo runs python.exe and build.rs falls back to `python` by
    # itself. PYTHON3 is left alone there, because build.rs reruns when it
    # changes: setting it here would rebuild the bindings whenever the build
    # alternates with plain cargo or rust-analyzer.
    if ((Get-SatellitePlatform) -ne 'windows' -and -not $env:PYTHON3 -and
        -not (Test-SatellitePython 'python3') -and (Test-SatellitePython 'python')) {
        Set-SatelliteEnv 'PYTHON3' 'python'
    }

    if ($platform -eq 'macos') {
        # GStreamer's `pkg-config` has to come before any other one, and the
        # unit tests load dylibs from the GStreamer distribution.
        $gstreamer = '/Library/Frameworks/GStreamer.framework/Versions/1.0'
        if (Test-Path $gstreamer) {
            Set-SatelliteEnv 'PATH' ("$gstreamer/bin" + $sep + $env:PATH)
            $fallback = "$gstreamer/lib"
            if ($env:DYLD_FALLBACK_LIBRARY_PATH) { $fallback += $sep + $env:DYLD_FALLBACK_LIBRARY_PATH }
            Set-SatelliteEnv 'DYLD_FALLBACK_LIBRARY_PATH' $fallback
        }
    }

    if ($platform -eq 'windows') {
        # GStreamer's `pkg-config` and DLLs have to be on PATH.
        $gstreamer = Get-SatelliteWindowsGStreamerRoot
        if ($gstreamer) {
            Set-SatelliteEnv 'PATH' ((Join-Path $gstreamer 'bin') + $sep + $env:PATH)
        } elseif ($script:SatelliteFeatureArgs -match 'media-gstreamer') {
            Write-SatelliteMessage ('warning: GStreamer not found. Run scripts\bootstrap.ps1, ' +
                'or pass --no-media to build without it.')
        }
    }
}

# Invoke-SatelliteCargo SUBCOMMAND EXTRA... runs a cargo subcommand on the `satellite`
# crate with the parsed profile, features and pass-through arguments. EXTRA
# comes last. The exit status is in $LASTEXITCODE afterwards.
function Invoke-SatelliteCargo([string]$Subcommand, [string[]]$Extra = @()) {
    $arguments = @($Subcommand)
    $hasManifest = $false
    foreach ($arg in $script:SatelliteCargoArgs) {
        if ($arg -eq '--') { break }
        if ($arg -eq '--manifest-path' -or $arg.StartsWith('--manifest-path=')) { $hasManifest = $true }
    }
    if (-not $hasManifest) {
        $arguments += @('--manifest-path', [IO.Path]::Combine($SatelliteRoot, 'src', 'servo', 'Cargo.toml'))
    }
    $arguments += $script:SatelliteProfileArgs
    $arguments += $script:SatelliteFeatureArgs
    $arguments += $script:SatelliteCargoArgs
    $arguments += $Extra
    # From the repository root: rustup and cargo find rust-toolchain.toml and
    # .cargo/config.toml from the working directory, not from the manifest path.
    Push-Location $SatelliteRoot
    try {
        Invoke-SatelliteCommand 'cargo' $arguments
    } finally {
        Pop-Location
    }
}
