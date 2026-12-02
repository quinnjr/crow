# Copyright (c) 2026 Joseph Quinn
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Installs what is needed to build, lint and test Crow on Windows: the system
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
cargo tools that are needed to build, lint and test Crow on Windows. On Linux
and macOS, use scripts/bootstrap.sh.

Options:
  -y, --yes          Install system packages without asking first
      --skip-platform  Don't install system packages or GStreamer
      --skip-lints   Don't install taplo and crown
      --skip-nextest Don't install cargo-nextest
  -h, --help         Show this help

Set CROW_DRY_RUN=1 to print the commands instead of running them.
'@
            exit 0
        }
        default { Stop-Crow "unknown option: $arg" }
    }
}

# Confirm-Crow asks before changing the system, unless --yes was given.
function Confirm-Crow([string]$What) {
    if ($assumeYes) { return }
    if ([Console]::IsInputRedirected -or -not [Environment]::UserInteractive) {
        Stop-Crow ('refusing to install system packages without asking. ' +
            'Pass --yes to install them, or --skip-platform to skip them.')
    }
    $answer = Read-Host "About to $What. Proceed? [y/N]"
    if ($answer -ne 'y' -and $answer -ne 'Y') { Stop-Crow 'stopped; no system packages were installed.' }
}

# Get-CrowDownload URL DESTINATION downloads a file.
function Get-CrowDownload([string]$Url, [string]$Destination) {
    Invoke-CrowStep "download $Url -> $Destination" {
        $ProgressPreference = 'SilentlyContinue'
        Invoke-WebRequest -UseBasicParsing -Uri $Url -OutFile $Destination
    }
}

function Install-WingetPackages {
    if (-not (Test-CrowCommand 'winget')) {
        Stop-Crow ('winget not found. Install App Installer from the Microsoft Store, ' +
            'or install CMake, LLVM, Ninja and the WiX Toolset yourself.')
    }
    # Tools like LLVM and CMake may already be installed by the user, so they
    # are not upgraded.
    $arguments = @('import', (Join-Path $PackagesDir 'winget.json'), '--no-upgrade')
    if ($assumeYes) {
        $arguments += @('--disable-interactivity', '--accept-package-agreements', '--accept-source-agreements')
    }
    Invoke-CrowCommand 'winget' $arguments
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
    if ((Test-CrowDryRun) -or ((Test-Path $llvmBin) -and -not ($userPath.Split(';') -contains $llvmBin))) {
        Invoke-CrowStep "add $llvmBin to the user's PATH" {
            [Environment]::SetEnvironmentVariable('PATH', ($userPath.TrimEnd(';') + ';' + $llvmBin), 'User')
            $env:PATH = $env:PATH + ';' + $llvmBin
        }
    }
}

# Installs GStreamer's libraries and development files into
# <target>\dependencies, where the other scripts look for it first.
function Install-GStreamer {
    $root = Get-CrowWindowsGStreamerRoot
    if ($root -and (Test-Path ([IO.Path]::Combine($root, 'lib', 'pkgconfig', 'gobject-2.0.pc'))) -and -not (Test-CrowDryRun)) {
        return
    }
    if ((Get-CrowGStreamerArch) -ne 'X86_64') {
        Write-CrowMessage ('warning: GStreamer can only be installed automatically on x86-64. ' +
            'Install it yourself, or build with --no-media.')
        return
    }

    $dependencies = Join-Path (Get-CrowTargetDir) 'dependencies'
    $temp = Join-Path ([IO.Path]::GetTempPath()) ([IO.Path]::GetRandomFileName())
    Invoke-CrowStep "create $dependencies and $temp" {
        New-Item -ItemType Directory -Force -Path $dependencies | Out-Null
        New-Item -ItemType Directory -Force -Path $temp | Out-Null
    }
    try {
        foreach ($package in @("gstreamer-1.0-msvc-x86_64-$GStreamerVersion.msi", "gstreamer-1.0-devel-msvc-x86_64-$GStreamerVersion.msi")) {
            $msi = Join-Path $temp $package
            Get-CrowDownload "$DepsUrl/$package" $msi
            # An administrative install unpacks the package into TARGETDIR. It
            # needs elevation, so Windows asks for permission.
            Invoke-CrowStep "msiexec /a $msi TARGETDIR=$dependencies /qn (elevated)" {
                $process = Start-Process -FilePath 'msiexec.exe' -Verb RunAs -Wait -PassThru `
                    -ArgumentList @('/a', "`"$msi`"", "TARGETDIR=`"$dependencies`"", '/qn')
                if ($process.ExitCode -ne 0) { Stop-Crow "installing $package failed with exit code $($process.ExitCode)" }
            }
        }
    } finally {
        if (Test-Path $temp) { Remove-Item -Recurse -Force -Path $temp }
    }
}

function Install-PlatformPackages {
    if ((Get-CrowPlatform) -ne 'windows') {
        Stop-Crow ('bootstrap.ps1 installs system packages on Windows only. ' +
            'On Linux and macOS, run scripts/bootstrap.sh, or pass --skip-platform.')
    }
    Confirm-Crow 'install CMake, LLVM, Ninja and the WiX Toolset with winget, and GStreamer'
    Install-WingetPackages
    Add-LlvmToPath
    Install-GStreamer
}

function Install-RustToolchain {
    if (-not (Test-CrowCommand 'rustup')) {
        Write-CrowMessage 'warning: rustup not found. Make sure the toolchain in rust-toolchain.toml is installed.'
        return
    }
    Push-Location $CrowRoot
    try {
        # Newer versions of rustup don't install the toolchain on their own.
        $installed = $false
        if (-not (Test-CrowDryRun)) {
            # See Invoke-CrowCommand: stderr must not end the script.
            $ErrorActionPreference = 'Continue'
            & rustup show active-toolchain *> $null
            $ErrorActionPreference = 'Stop'
            $installed = ($LASTEXITCODE -eq 0)
        }
        if (-not $installed) {
            Invoke-CrowCommand 'rustup' @('toolchain', 'install')
            if ($LASTEXITCODE -ne 0) { Stop-Crow 'installing the Rust toolchain failed.' }
        }
    } finally {
        Pop-Location
    }
}

function Install-CargoBinstall {
    if (-not (Test-CrowCommand 'cargo-binstall')) {
        Invoke-CrowCommand 'cargo' @('install', '--locked', "cargo-binstall@$CargoBinstallVersion")
        if ($LASTEXITCODE -ne 0) { Stop-Crow 'installing cargo-binstall failed.' }
    }
}

function Install-CargoTools {
    if (-not (Test-CrowCommand 'cargo') -and -not (Test-CrowDryRun)) {
        Stop-Crow 'cargo not found. Install Rust with rustup: https://rustup.rs'
    }
    if (-not $skipNextest -and -not (Test-CrowCommand 'cargo-nextest')) {
        Install-CargoBinstall
        Invoke-CrowCommand 'cargo' @('binstall', '--no-confirm', "cargo-nextest@$CargoNextestVersion")
        if ($LASTEXITCODE -ne 0) { Stop-Crow 'installing cargo-nextest failed.' }
    }
    if (-not $skipLints) {
        if (-not (Test-CrowCommand 'taplo')) {
            Install-CargoBinstall
            Invoke-CrowCommand 'cargo' @('binstall', '--no-confirm', 'taplo-cli')
            if ($LASTEXITCODE -ne 0) { Stop-Crow 'installing taplo failed.' }
        }
        # crown is always reinstalled, because it has to match the toolchain.
        # Installing from the repository root builds it with the pinned
        # toolchain, which has rustc-dev.
        Push-Location $CrowRoot
        try {
            Invoke-CrowCommand 'cargo' @('install', '--path', [IO.Path]::Combine($CrowRoot, 'support', 'crown'))
        } finally {
            Pop-Location
        }
        if ($LASTEXITCODE -ne 0) { Stop-Crow 'installing crown failed.' }
    }
}

# Test-Python fails unless there is a Python 3.10 or newer for the build to use:
# the one PYTHON3 names, or else `python3` or `python`.
function Test-Python {
    $candidates = @('python3', 'python')
    if ($env:PYTHON3) { $candidates = @($env:PYTHON3) }
    foreach ($python in $candidates) {
        if (Test-CrowPython $python) { return }
    }
    foreach ($python in $candidates) {
        if (-not (Test-CrowCommand $python)) { continue }
        $ErrorActionPreference = 'Continue'
        $version = (& $python --version 2>&1 | Out-String).Trim()
        $ran = ($LASTEXITCODE -eq 0)
        $ErrorActionPreference = 'Stop'
        if ($ran -and $version) {
            Stop-Crow ("$python is $version, which is too old for the build. " +
                'Install Python 3.10 or newer, or set PYTHON3.')
        }
    }
    Stop-Crow ('Python is required at build time by the WebIDL bindings generator and Stylo. ' +
        'Install Python 3.10 or newer, or set PYTHON3.')
}

if (-not $skipPlatform) { Install-PlatformPackages }
# Before the long cargo installs, so that a missing Python is found early.
Test-Python
Install-RustToolchain
Install-CargoTools

Write-CrowMessage 'Bootstrap finished.'
exit 0
