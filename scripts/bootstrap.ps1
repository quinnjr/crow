# Copyright (c) 2026 Joseph Quinn
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Installs what is needed to build, lint and test Satellite on Windows: the system
# packages, GStreamer, the Rust toolchain, and the cargo tools the
# other scripts use. The PowerShell version of bootstrap.sh, which handles
# Linux and macOS.

#Requires -Version 5.1
. (Join-Path $PSScriptRoot 'lib/env.ps1')

$PackagesDir = Join-Path $PSScriptRoot 'packages'
$DepsUrl = 'https://github.com/servo/servo-build-deps/releases/download/msvc-deps'
$GStreamerVersion = '1.22.8'
# cargo-binstall 1.28.0 needs a newer Rust than older toolchains have.
$CargoBinstallVersion = '1.27.0'
# Keep in sync with .github/actions/setup-ci/action.yml and bootstrap.sh.
$CargoNextestVersion = '0.9.140'

$assumeYes = $false
$skipPlatform = $false
$skipLints = $false
$skipNextest = $false

foreach ($arg in $args) {
    switch -CaseSensitive ($arg) {
        { $_ -in @('-y', '--yes') } { $assumeYes = $true; break }
        '--skip-platform' { $skipPlatform = $true; break }
        '--skip-lints' { $skipLints = $true; break }
        '--skip-nextest' { $skipNextest = $true; break }
        { $_ -in @('-h', '--help') } {
            Write-Output @'
Usage: scripts\bootstrap.ps1 [options]

Install the system packages, GStreamer, the Rust toolchain and the
cargo tools that are needed to build, lint and test Satellite on Windows. On Linux
and macOS, use scripts/bootstrap.sh.

Options:
  -y, --yes          Install system packages without asking first
      --skip-platform  Don't install system packages or GStreamer
      --skip-lints   Don't install taplo and crown
      --skip-nextest Don't install cargo-nextest
  -h, --help         Show this help

Set SATELLITE_DRY_RUN=1 to print the commands instead of running them.
'@
            exit 0
        }
        default { Stop-Satellite "unknown option: $arg" }
    }
}

# Confirm-Satellite asks before changing the system, unless --yes was given.
function Confirm-Satellite([string]$What) {
    if ($assumeYes) { return }
    if ([Console]::IsInputRedirected -or -not [Environment]::UserInteractive) {
        Stop-Satellite ('refusing to install system packages without asking. ' +
            'Pass --yes to install them, or --skip-platform to skip them.')
    }
    $answer = Read-Host "About to $What. Proceed? [y/N]"
    if ($answer -ne 'y' -and $answer -ne 'Y') { Stop-Satellite 'stopped; no system packages were installed.' }
}

# Get-SatelliteDownload URL DESTINATION downloads a file.
function Get-SatelliteDownload([string]$Url, [string]$Destination) {
    Invoke-SatelliteStep "download $Url -> $Destination" {
        $ProgressPreference = 'SilentlyContinue'
        Invoke-WebRequest -UseBasicParsing -Uri $Url -OutFile $Destination
    }
}

function Install-WingetPackages {
    if (-not (Test-SatelliteCommand 'winget')) {
        Stop-Satellite ('winget not found. Install App Installer from the Microsoft Store, ' +
            'or install CMake, LLVM, Ninja and the WiX Toolset yourself.')
    }
    # Tools like LLVM and CMake may already be installed by the user, so they
    # are not upgraded.
    $arguments = @('import', (Join-Path $PackagesDir 'winget.json'), '--no-upgrade')
    if ($assumeYes) {
        $arguments += @('--disable-interactivity', '--accept-package-agreements', '--accept-source-agreements')
    }
    Invoke-SatelliteCommand 'winget' $arguments
    # winget returns an error when every package is already installed, so
    # the result is not checked. A missing tool shows up in the build.
}

# winget doesn't add LLVM to PATH, so add its default location to the user's
# PATH for future sessions and to this one.
function Add-LlvmToPath {
    $programFiles = $env:ProgramFiles
    if (-not $programFiles) { $programFiles = 'C:\Program Files' }
    $llvmBin = [IO.Path]::Combine($programFiles, 'LLVM', 'bin')
    $userPath = [Environment]::GetEnvironmentVariable('PATH', 'User')
    if (-not $userPath) { $userPath = '' }
    if ((Test-SatelliteDryRun) -or ((Test-Path $llvmBin) -and -not ($userPath.Split(';') -contains $llvmBin))) {
        Invoke-SatelliteStep "add $llvmBin to the user's PATH" {
            [Environment]::SetEnvironmentVariable('PATH', ($userPath.TrimEnd(';') + ';' + $llvmBin), 'User')
            $env:PATH = $env:PATH + ';' + $llvmBin
        }
    }
}

# Installs GStreamer's libraries and development files into
# <target>\dependencies, where the other scripts look for it first.
function Install-GStreamer {
    $root = Get-SatelliteWindowsGStreamerRoot
    if ($root -and (Test-Path ([IO.Path]::Combine($root, 'lib', 'pkgconfig', 'gobject-2.0.pc'))) -and -not (Test-SatelliteDryRun)) {
        return
    }
    if ((Get-SatelliteGStreamerArch) -ne 'X86_64') {
        Write-SatelliteMessage ('warning: GStreamer can only be installed automatically on x86-64. ' +
            'Install it yourself, or build with --no-media.')
        return
    }

    $dependencies = Join-Path (Get-SatelliteTargetDir) 'dependencies'
    $temp = Join-Path ([IO.Path]::GetTempPath()) ([IO.Path]::GetRandomFileName())
    Invoke-SatelliteStep "create $dependencies and $temp" {
        New-Item -ItemType Directory -Force -Path $dependencies | Out-Null
        New-Item -ItemType Directory -Force -Path $temp | Out-Null
    }
    try {
        foreach ($package in @("gstreamer-1.0-msvc-x86_64-$GStreamerVersion.msi", "gstreamer-1.0-devel-msvc-x86_64-$GStreamerVersion.msi")) {
            $msi = Join-Path $temp $package
            Get-SatelliteDownload "$DepsUrl/$package" $msi
            # An administrative install unpacks the package into TARGETDIR. It
            # needs elevation, so Windows asks for permission.
            Invoke-SatelliteStep "msiexec /a $msi TARGETDIR=$dependencies /qn (elevated)" {
                $process = Start-Process -FilePath 'msiexec.exe' -Verb RunAs -Wait -PassThru `
                    -ArgumentList @('/a', "`"$msi`"", "TARGETDIR=`"$dependencies`"", '/qn')
                if ($process.ExitCode -ne 0) { Stop-Satellite "installing $package failed with exit code $($process.ExitCode)" }
            }
        }
    } finally {
        if (Test-Path $temp) { Remove-Item -Recurse -Force -Path $temp }
    }
}

function Install-PlatformPackages {
    if ((Get-SatellitePlatform) -ne 'windows') {
        Stop-Satellite ('bootstrap.ps1 installs system packages on Windows only. ' +
            'On Linux and macOS, run scripts/bootstrap.sh, or pass --skip-platform.')
    }
    Confirm-Satellite 'install CMake, LLVM, Ninja and the WiX Toolset with winget, and GStreamer'
    Install-WingetPackages
    Add-LlvmToPath
    Install-GStreamer
}

function Install-RustToolchain {
    if (-not (Test-SatelliteCommand 'rustup')) {
        Write-SatelliteMessage 'warning: rustup not found. Make sure the toolchain in rust-toolchain.toml is installed.'
        return
    }
    Push-Location $SatelliteRoot
    try {
        # Newer versions of rustup don't install the toolchain on their own.
        $installed = $false
        if (-not (Test-SatelliteDryRun)) {
            # See Invoke-SatelliteCommand: stderr must not end the script.
            $ErrorActionPreference = 'Continue'
            & rustup show active-toolchain *> $null
            $ErrorActionPreference = 'Stop'
            $installed = ($LASTEXITCODE -eq 0)
        }
        if (-not $installed) {
            Invoke-SatelliteCommand 'rustup' @('toolchain', 'install')
            if ($LASTEXITCODE -ne 0) { Stop-Satellite 'installing the Rust toolchain failed.' }
        }
    } finally {
        Pop-Location
    }
}

function Install-CargoBinstall {
    if (-not (Test-SatelliteCommand 'cargo-binstall')) {
        Invoke-SatelliteCommand 'cargo' @('install', '--locked', "cargo-binstall@$CargoBinstallVersion")
        if ($LASTEXITCODE -ne 0) { Stop-Satellite 'installing cargo-binstall failed.' }
    }
}

function Install-CargoTools {
    if (-not (Test-SatelliteCommand 'cargo') -and -not (Test-SatelliteDryRun)) {
        Stop-Satellite 'cargo not found. Install Rust with rustup: https://rustup.rs'
    }
    if (-not $skipNextest -and -not (Test-SatelliteCommand 'cargo-nextest')) {
        Install-CargoBinstall
        Invoke-SatelliteCommand 'cargo' @('binstall', '--no-confirm', "cargo-nextest@$CargoNextestVersion")
        if ($LASTEXITCODE -ne 0) { Stop-Satellite 'installing cargo-nextest failed.' }
    }
    if (-not $skipLints) {
        if (-not (Test-SatelliteCommand 'taplo')) {
            Install-CargoBinstall
            Invoke-SatelliteCommand 'cargo' @('binstall', '--no-confirm', 'taplo-cli')
            if ($LASTEXITCODE -ne 0) { Stop-Satellite 'installing taplo failed.' }
        }
        # crown is always reinstalled, because it has to match the toolchain.
        # Installing from the repository root builds it with the pinned
        # toolchain, which has rustc-dev.
        Push-Location $SatelliteRoot
        try {
            Invoke-SatelliteCommand 'cargo' @('install', '--path', [IO.Path]::Combine($SatelliteRoot, 'support', 'crown'))
        } finally {
            Pop-Location
        }
        if ($LASTEXITCODE -ne 0) { Stop-Satellite 'installing crown failed.' }
    }
}

# Test-Python fails unless there is a Python 3.10 or newer for the build to use:
# the one PYTHON3 names, or else `python3` or `python`.
function Test-Python {
    $candidates = @('python3', 'python')
    if ($env:PYTHON3) { $candidates = @($env:PYTHON3) }
    foreach ($python in $candidates) {
        if (Test-SatellitePython $python) { return }
    }
    foreach ($python in $candidates) {
        if (-not (Test-SatelliteCommand $python)) { continue }
        $ErrorActionPreference = 'Continue'
        $version = (& $python --version 2>&1 | Out-String).Trim()
        $ran = ($LASTEXITCODE -eq 0)
        $ErrorActionPreference = 'Stop'
        if ($ran -and $version) {
            Stop-Satellite ("$python is $version, which is too old for the build. " +
                'Install Python 3.10 or newer, or set PYTHON3.')
        }
    }
    Stop-Satellite ('Python is required at build time by the WebIDL bindings generator and Stylo. ' +
        'Install Python 3.10 or newer, or set PYTHON3.')
}

if (-not $skipPlatform) { Install-PlatformPackages }
# Before the long cargo installs, so that a missing Python is found early.
Test-Python
Install-RustToolchain
Install-CargoTools

Write-SatelliteMessage 'Bootstrap finished.'
exit 0
