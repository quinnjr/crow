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
# and runs cargo with the manifest path and the feature set that the `crow`
# crate is built, linted and tested with.
#
# Set `CROW_DRY_RUN=1` to print the commands instead of running them.
# Set `CROW_PLATFORM` to `windows`, `macos` or `linux` to override the
# detected system; the tests use this.
#
# The scripts are written for Windows PowerShell 5.1 and PowerShell 7. So far
# they have only been run with PowerShell 7 on Linux, not on Windows.

Set-StrictMode -Version 3
$ErrorActionPreference = 'Stop'

$CrowRoot = (Resolve-Path ([IO.Path]::Combine($PSScriptRoot, '..', '..'))).Path

# The engine features that an embedder like servoshell turns on. Without them
# a large part of the engine is not built, linted or tested. Keep in sync with
# lib/env.sh.
$CrowDefaultFeatures = @(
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
$CrowRustfmtArgs = @(
    '--config', 'unstable_features=true',
    '--config', 'binop_separator=Back',
    '--config', 'imports_granularity=Module',
    '--config', 'group_imports=StdExternalCrate'
)

# The TOML files that `taplo` formats, relative to the repository root. Keep in
# sync with lib/env.sh.
$CrowTomlGlobs = @(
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

$CrowProfileArgs = @()
$CrowFeatureArgs = @()
# The features the caller asked for, without the default ones or `crown`, for
# packages other than `crow`, which may not have the engine features.
$CrowExtraFeatures = @()
# Every feature for the `crow` crate: the defaults, the caller's, and `crown`.
$CrowEngineFeatures = @()
# The packages given with -p or --package.
$CrowPackages = @()
$CrowCargoArgs = @()
$CrowProfileName = 'dev'
$CrowHasPackage = $false
$CrowUseCrown = $false

# The original values of the environment variables a script changes, so that
# Restore-CrowEnv can put them back. A script run from an interactive session
# shares that session's environment.
$CrowSavedEnv = @{}

$CrowCommonUsage = @'
Common options:
  -d, --dev            Build with the dev profile (the default)
  -r, --release        Build with the release profile
      --profile NAME   Build with the named cargo profile
      --features LIST  Space-separated features to add to the default set
      --no-media       Leave out the media-gstreamer feature
      --use-crown      Compile with the crown lint plugin (support/crown)
  -p, --package NAME   Work on one package. The features go to the crow crate
                       (as crow/FEATURE, unless FEATURE names its crate) only
                       if it is one of the packages
  -h, --help           Show this help

Anything else is passed to cargo. In a PowerShell session, quote a bare '--'
(as '--'), or PowerShell removes it. Cargo runs from the repository root, so
that it uses the pinned toolchain and .cargo/config.toml; relative paths in its
arguments are relative to the root. Set CROW_DRY_RUN=1 to print the commands
instead of running them.
'@

function Get-CrowPlatform {
    if ($env:CROW_PLATFORM) { return $env:CROW_PLATFORM }
    if ($PSVersionTable.PSEdition -eq 'Desktop') { return 'windows' }
    if ($IsWindows) { return 'windows' }
    if ($IsMacOS) { return 'macos' }
    return 'linux'
}

function Test-CrowDryRun {
    return ($env:CROW_DRY_RUN -eq '1')
}

function Write-CrowMessage([string]$Message) {
    [Console]::Error.WriteLine($Message)
}

# Stop-Crow prints an error and exits the calling script with status 1.
function Stop-Crow([string]$Message) {
    Write-CrowMessage "error: $Message"
    Restore-CrowEnv
    exit 1
}

# Set-CrowEnv NAME VALUE sets an environment variable for this script only.
function Set-CrowEnv([string]$Name, [string]$Value) {
    if (-not $script:CrowSavedEnv.ContainsKey($Name)) {
        $script:CrowSavedEnv[$Name] = [Environment]::GetEnvironmentVariable($Name)
    }
    Set-Item -Path "env:$Name" -Value $Value
}

# Restore-CrowEnv puts back the environment variables that Set-CrowEnv changed.
# Every script calls it in a `finally` block. A variable that was not set
# before is removed: [Environment]::SetEnvironmentVariable would leave it set
# to an empty string, and cargo fails when RUSTC is empty.
function Restore-CrowEnv {
    foreach ($name in @($script:CrowSavedEnv.Keys)) {
        $value = $script:CrowSavedEnv[$name]
        if ($null -eq $value) {
            Remove-Item -Path "env:$name" -ErrorAction SilentlyContinue
        } else {
            Set-Item -Path "env:$name" -Value $value
        }
    }
    $script:CrowSavedEnv = @{}
}

function Test-CrowCommand([string]$Name) {
    return [bool](Get-Command $Name -CommandType Application -ErrorAction SilentlyContinue)
}

# Write-CrowUsage prints the calling script's usage text and the common options.
function Write-CrowUsage([string]$Usage) {
    Write-Output $Usage
    Write-Output ''
    Write-Output $CrowCommonUsage
}

# ConvertTo-CrowQuoted quotes an argument for printing, the way PowerShell
# would need it typed.
function ConvertTo-CrowQuoted([string]$Argument) {
    if ($Argument -eq '') { return "''" }
    # `@` and `#` are only special at the start of a word.
    if ($Argument -match "[\s'`"`$;&|<>(){},``]" -or $Argument -match '^[@#]') {
        return "'" + $Argument.Replace("'", "''") + "'"
    }
    return $Argument
}

# Test-CrowPython NAME tells whether NAME is a Python that runs and is new
# enough for the build: 3.10 or newer, as in src/script_bindings/build.rs.
# On Windows, `python3.exe` may be a placeholder that only opens the Microsoft
# Store, and it fails this test.
function Test-CrowPython([string]$Name) {
    if (-not (Test-CrowCommand $Name)) { return $false }
    $ErrorActionPreference = 'Continue'
    & $Name -c 'import sys; sys.exit(sys.version_info < (3, 10))' *> $null
    return ($LASTEXITCODE -eq 0)
}

# Invoke-CrowCommand COMMAND ARGS... runs a program. Its exit status is in
# $LASTEXITCODE afterwards. With CROW_DRY_RUN=1 it prints the command on one
# line instead, and sets $LASTEXITCODE to 0.
#
# Don't capture this function's output: the program's output goes through it.
function Invoke-CrowCommand([string]$Command, [string[]]$Arguments = @()) {
    if (Test-CrowDryRun) {
        $quoted = @($Command) + @($Arguments | ForEach-Object { ConvertTo-CrowQuoted $_ })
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

# Invoke-CrowStep DESCRIPTION ACTION runs a PowerShell action, such as a
# download. With CROW_DRY_RUN=1 it prints the description instead.
function Invoke-CrowStep([string]$Description, [scriptblock]$Action) {
    if (Test-CrowDryRun) {
        Write-Output $Description
        return
    }
    & $Action
}

# ConvertFrom-CrowArgs ARGS reads the common flags. It fills CrowProfileArgs,
# CrowFeatureArgs, CrowExtraFeatures, CrowEngineFeatures, CrowPackages and
# CrowCargoArgs, and sets CrowProfileName, CrowHasPackage and CrowUseCrown.
function ConvertFrom-CrowArgs([string[]]$Arguments, [string]$Usage) {
    $media = $true
    $extraFeatures = @()
    $features = @()
    $script:CrowProfileArgs = @()
    $script:CrowFeatureArgs = @()
    $script:CrowExtraFeatures = @()
    $script:CrowEngineFeatures = @()
    $script:CrowPackages = @()
    $script:CrowCargoArgs = @()
    $script:CrowProfileName = 'dev'
    $script:CrowHasPackage = $false
    $script:CrowUseCrown = $false

    $i = 0
    while ($i -lt $Arguments.Count) {
        $arg = $Arguments[$i]
        switch -CaseSensitive -Regex ($arg) {
            '^(-h|--help)$' {
                Write-CrowUsage $Usage
                Restore-CrowEnv
                exit 0
            }
            '^(-d|--dev)$' {
                $script:CrowProfileName = 'dev'
                $script:CrowProfileArgs = @()
                break
            }
            '^(-r|--release)$' {
                $script:CrowProfileName = 'release'
                $script:CrowProfileArgs = @('--release')
                break
            }
            '^--profile$' {
                if ($i + 1 -ge $Arguments.Count) { Stop-Crow '--profile needs a profile name' }
                $i++
                $script:CrowProfileName = $Arguments[$i]
                $script:CrowProfileArgs = @('--profile', $Arguments[$i])
                break
            }
            '^--profile=' {
                $script:CrowProfileName = $arg.Substring('--profile='.Length)
                $script:CrowProfileArgs = @('--profile', $script:CrowProfileName)
                break
            }
            '^--features$' {
                if ($i + 1 -ge $Arguments.Count) { Stop-Crow '--features needs a list of features' }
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
                $script:CrowUseCrown = $true
                break
            }
            '^(-p|--package)$' {
                if ($i + 1 -ge $Arguments.Count) { Stop-Crow "$arg needs a package name" }
                $script:CrowHasPackage = $true
                $script:CrowPackages += $Arguments[$i + 1]
                $script:CrowCargoArgs += @($arg, $Arguments[$i + 1])
                $i++
                break
            }
            '^--package=' {
                $script:CrowHasPackage = $true
                $script:CrowPackages += $arg.Substring('--package='.Length)
                $script:CrowCargoArgs += @($arg)
                break
            }
            '^-p.' {
                # Cargo also takes the package joined to the flag, as -pNAME or
                # -p=NAME. Pass it on as `-p NAME`, the form the other scripts read.
                $package = $arg.Substring(2)
                if ($package.StartsWith('=')) { $package = $package.Substring(1) }
                $script:CrowHasPackage = $true
                $script:CrowPackages += $package
                $script:CrowCargoArgs += @('-p', $package)
                break
            }
            '^--$' {
                $script:CrowCargoArgs += @($Arguments[$i..($Arguments.Count - 1)])
                $i = $Arguments.Count
                break
            }
            default {
                $script:CrowCargoArgs += @($arg)
            }
        }
        $i++
    }

    $engine = @()
    foreach ($feature in $CrowDefaultFeatures) {
        if ($feature -eq 'media-gstreamer' -and -not $media) { continue }
        $engine += $feature
    }
    # Windows has no WGL-based GL context in this build.
    if ((Get-CrowPlatform) -eq 'windows') { $engine += 'no-wgl' }
    $engine += $extraFeatures
    $script:CrowExtraFeatures = @($extraFeatures)

    if ($script:CrowUseCrown) {
        $current = $env:CARGO_BUILD_RUSTC
        if ($current -and $current -ne 'crown') {
            Stop-Crow ("--use-crown was given, but CARGO_BUILD_RUSTC is already set to ``$current``. " +
                'Use only one of them.')
        }
        Set-CrowEnv 'CARGO_BUILD_RUSTC' 'crown'
        # Changing the compiler does not make cargo rebuild, so a feature is
        # used to invalidate its caches and lint again.
        # See https://github.com/servo/servo/issues/35072#issuecomment-2600749483
        $engine += 'crown'
    }
    $script:CrowEngineFeatures = @($engine)

    # With -p, features can only be given for the `crow` crate, as
    # crow/<feature>, and only when it is one of the packages. Other packages
    # may not have the engine features or `crown`, so they get only the
    # caller's, as with mach. --use-crown still compiles them with crown.
    if (-not $script:CrowHasPackage) {
        $features = $engine
    } elseif ($script:CrowPackages -contains 'crow') {
        # A feature that already names its crate, like servo-script/foo, is
        # passed as it is.
        $features = @($engine | ForEach-Object { if ($_ -like '*/*') { $_ } else { "crow/$_" } })
    } else {
        $features = $script:CrowExtraFeatures
    }

    if ($features.Count -gt 0) {
        $script:CrowFeatureArgs = @('--features', ($features -join ' '))
    }
}

function Get-CrowTargetDir {
    if ($env:CARGO_TARGET_DIR) { return $env:CARGO_TARGET_DIR }
    return (Join-Path $CrowRoot 'target')
}

# Get-CrowGStreamerArch gives the name GStreamer's Windows packages use for
# this machine's architecture.
function Get-CrowGStreamerArch {
    switch ($env:PROCESSOR_ARCHITECTURE) {
        'ARM64' { return 'ARM64' }
        'x86' { return 'X86' }
        default { return 'X86_64' }
    }
}

# Get-CrowWindowsGStreamerRoot finds GStreamer on Windows, or returns $null.
# The copy that bootstrap.ps1 installs comes first.
function Get-CrowWindowsGStreamerRoot {
    $arch = Get-CrowGStreamerArch
    $candidates = @(
        [IO.Path]::Combine((Get-CrowTargetDir), 'dependencies', 'gstreamer', '1.0', "msvc_$arch"),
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

# Initialize-CrowEnv sets the environment that builds and tests need, for this
# script only.
function Initialize-CrowEnv {
    $sep = [IO.Path]::PathSeparator
    $platform = Get-CrowPlatform

    # Suppress known false positives when sanitizing for memory leaks.
    $suppressions = [IO.Path]::Combine($CrowRoot, 'support', 'suppressed_leaks_for_asan.txt')
    Set-CrowEnv 'LSAN_OPTIONS' "$($env:LSAN_OPTIONS):suppressions=$suppressions"

    # Outside Windows, Stylo's build script runs `python3` unless PYTHON3 names
    # another Python, so point it at `python` when that is the only one. On
    # Windows, Stylo runs python.exe and build.rs falls back to `python` by
    # itself. PYTHON3 is left alone there, because build.rs reruns when it
    # changes: setting it here would rebuild the bindings whenever the build
    # alternates with plain cargo or rust-analyzer.
    if ((Get-CrowPlatform) -ne 'windows' -and -not $env:PYTHON3 -and
        -not (Test-CrowPython 'python3') -and (Test-CrowPython 'python')) {
        Set-CrowEnv 'PYTHON3' 'python'
    }

    if ($platform -eq 'macos') {
        # GStreamer's `pkg-config` has to come before any other one, and the
        # unit tests load dylibs from the GStreamer distribution.
        $gstreamer = '/Library/Frameworks/GStreamer.framework/Versions/1.0'
        if (Test-Path $gstreamer) {
            Set-CrowEnv 'PATH' ("$gstreamer/bin" + $sep + $env:PATH)
            $fallback = "$gstreamer/lib"
            if ($env:DYLD_FALLBACK_LIBRARY_PATH) { $fallback += $sep + $env:DYLD_FALLBACK_LIBRARY_PATH }
            Set-CrowEnv 'DYLD_FALLBACK_LIBRARY_PATH' $fallback
        }
    }

    if ($platform -eq 'windows') {
        # GStreamer's `pkg-config` and DLLs have to be on PATH.
        $gstreamer = Get-CrowWindowsGStreamerRoot
        if ($gstreamer) {
            Set-CrowEnv 'PATH' ((Join-Path $gstreamer 'bin') + $sep + $env:PATH)
        } elseif ($script:CrowFeatureArgs -match 'media-gstreamer') {
            Write-CrowMessage ('warning: GStreamer not found. Run scripts\bootstrap.ps1, ' +
                'or pass --no-media to build without it.')
        }
    }
}

# Invoke-CrowCargo SUBCOMMAND EXTRA... runs a cargo subcommand on the `crow`
# crate with the parsed profile, features and pass-through arguments. EXTRA
# comes last. The exit status is in $LASTEXITCODE afterwards.
function Invoke-CrowCargo([string]$Subcommand, [string[]]$Extra = @()) {
    $arguments = @($Subcommand)
    $hasManifest = $false
    foreach ($arg in $script:CrowCargoArgs) {
        if ($arg -eq '--') { break }
        if ($arg -eq '--manifest-path' -or $arg.StartsWith('--manifest-path=')) { $hasManifest = $true }
    }
    if (-not $hasManifest) {
        $arguments += @('--manifest-path', [IO.Path]::Combine($CrowRoot, 'src', 'servo', 'Cargo.toml'))
    }
    $arguments += $script:CrowProfileArgs
    $arguments += $script:CrowFeatureArgs
    $arguments += $script:CrowCargoArgs
    $arguments += $Extra
    # From the repository root: rustup and cargo find rust-toolchain.toml and
    # .cargo/config.toml from the working directory, not from the manifest path.
    Push-Location $CrowRoot
    try {
        Invoke-CrowCommand 'cargo' $arguments
    } finally {
        Pop-Location
    }
}
