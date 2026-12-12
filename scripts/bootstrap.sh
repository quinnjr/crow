#!/usr/bin/env bash
# Copyright (c) 2026 Joseph Quinn
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Installs what is needed to build, lint and test Satellite: the system packages,
# the Rust toolchain, and the cargo tools the other scripts use.

set -euo pipefail

# shellcheck source=scripts/lib/env.sh
source "$(dirname "${BASH_SOURCE[0]}")/lib/env.sh"

PACKAGES_DIR="$SATELLITE_ROOT/scripts/packages"
# cargo-binstall 1.28.0 needs a newer Rust than older toolchains have.
CARGO_BINSTALL_VERSION="1.27.0"
# Keep in sync with .github/actions/setup-ci/action.yml.
CARGO_NEXTEST_VERSION="0.9.140"
# On macOS only the official GStreamer distribution is supported.
GSTREAMER_MACOS_URL="https://github.com/servo/servo-build-deps/releases/download/macOS"
GSTREAMER_MACOS_VERSION="1.22.3"
GSTREAMER_MACOS_ROOT="/Library/Frameworks/GStreamer.framework/Versions/1.0"

assume_yes=0
skip_platform=0
skip_lints=0
skip_nextest=0

usage() {
    cat <<USAGE
Usage: scripts/bootstrap.sh [options]

Install the system packages, the Rust toolchain and the cargo tools that are
needed to build, lint and test Satellite.

Options:
  -y, --yes          Install system packages without asking first
      --skip-platform  Don't install system packages
      --skip-lints   Don't install taplo and crown
      --skip-nextest Don't install cargo-nextest
  -h, --help         Show this help

Set SATELLITE_DRY_RUN=1 to print the commands instead of running them.
USAGE
}

while (($# > 0)); do
    case "$1" in
        -y | --yes) assume_yes=1 ;;
        --skip-platform) skip_platform=1 ;;
        --skip-lints) skip_lints=1 ;;
        --skip-nextest) skip_nextest=1 ;;
        -h | --help)
            usage
            exit 0
            ;;
        *) satellite_die "unknown option: $1" ;;
    esac
    shift
done

has() {
    command -v "$1" >/dev/null 2>&1
}

# read_packages FILE prints the packages in a list file, one per line.
read_packages() {
    grep -v -e '^[[:space:]]*#' -e '^[[:space:]]*$' "$1"
}

# confirm COMMAND... asks before running a command that changes the system.
confirm() {
    local answer
    if ((assume_yes == 1)); then
        return 0
    fi
    if [[ ! -t 0 ]]; then
        satellite_die "refusing to install system packages without asking." \
            "Pass --yes to install them, or --skip-platform to skip them."
    fi
    printf 'About to run:\n  %s\n' "$*" >&2
    read -r -p "Proceed? [y/N] " answer
    [[ "$answer" == "y" || "$answer" == "Y" ]] || satellite_die "stopped; no system packages were installed."
}

# as_root COMMAND... runs a command with sudo unless already root.
as_root() {
    if [[ "$(id -u)" == "0" ]]; then
        satellite_run "$@"
    else
        has sudo || satellite_die "sudo not found. Run this as root, or install these yourself: ${*}"
        satellite_run sudo "$@"
    fi
}

# install_macos_gstreamer installs the official GStreamer packages, which need
# root. Without --yes and without a terminal to ask on, it says how to install
# them by hand and carries on.
install_macos_gstreamer() {
    local libs="gstreamer-1.0-$GSTREAMER_MACOS_VERSION-universal.pkg"
    local devel="gstreamer-1.0-devel-$GSTREAMER_MACOS_VERSION-universal.pkg"
    local dir package

    if [[ -d "$GSTREAMER_MACOS_ROOT" ]] && [[ "${SATELLITE_DRY_RUN:-0}" != "1" ]]; then
        return 0
    fi
    if ((assume_yes == 0)) && [[ ! -t 0 ]]; then
        {
            echo "warning: GStreamer was not installed, because it needs root. Either run"
            echo "scripts/bootstrap.sh --yes, or install it yourself:"
            echo "  curl -L -o /tmp/$libs $GSTREAMER_MACOS_URL/$libs"
            echo "  curl -L -o /tmp/$devel $GSTREAMER_MACOS_URL/$devel"
            echo "  sudo installer -pkg /tmp/$libs -target / && sudo installer -pkg /tmp/$devel -target /"
            echo "Or build without it with --no-media."
        } >&2
        return 0
    fi
    confirm "install GStreamer $GSTREAMER_MACOS_VERSION into /Library/Frameworks"

    dir="$(mktemp -d)"
    for package in "$libs" "$devel"; do
        satellite_run curl -L --fail -o "$dir/$package" "$GSTREAMER_MACOS_URL/$package"
        satellite_run sudo installer -pkg "$dir/$package" -target /
    done
    rm -rf "$dir"
}

install_platform_packages() {
    local packages=() known=() package

    if [[ -f /etc/NIXOS ]]; then
        echo "NixOS: use nix-shell (shell.nix). No system packages are installed." >&2
        return 0
    fi

    if [[ "$(uname -s)" == "Darwin" ]]; then
        has brew || satellite_die "Homebrew not found. Install it from https://brew.sh and run this again."
        satellite_run brew bundle install --file "$PACKAGES_DIR/Brewfile"
        install_macos_gstreamer
        return 0
    fi

    if has apt-get; then
        while IFS= read -r package; do packages+=("$package"); done < <(read_packages "$PACKAGES_DIR/apt.txt")
        confirm apt-get install "${packages[@]}"
        as_root apt-get update
        # Debian doesn't have every package that Ubuntu has, and newer releases
        # drop or rename some, so leave out the ones that apt can't install.
        # A simulated install answers that without root: it accepts a virtual
        # package that another package provides, and says "no installation
        # candidate" for a name that other packages still mention but nothing
        # provides any more (for which `apt-cache show` succeeds). Only those
        # two answers skip a package. Any other failure, such as a dependency
        # problem or a broken system, keeps it, so that the real install below
        # shows apt's own error instead of the package going missing quietly.
        echo "Checking which packages apt can install..." >&2
        local answer
        for package in "${packages[@]}"; do
            if answer="$(LC_ALL=C apt-get install -s --no-install-recommends "$package" 2>&1)"; then
                known+=("$package")
            elif [[ "$answer" == *"has no installation candidate"* || "$answer" == *"Unable to locate package"* ]]; then
                echo "Skipping $package: apt can't install it on this system." >&2
            else
                known+=("$package")
            fi
        done
        ((${#known[@]} > 0)) || satellite_die "apt can't install any of the packages in $PACKAGES_DIR/apt.txt." \
            "Run \`sudo apt-get update\` to fetch the package lists, and try again."
        as_root apt-get install -y --no-install-recommends "${known[@]}"
    elif has dnf; then
        while IFS= read -r package; do packages+=("$package"); done < <(read_packages "$PACKAGES_DIR/dnf.txt")
        confirm dnf install "${packages[@]}"
        as_root dnf install -y "${packages[@]}"
    elif has pacman; then
        while IFS= read -r package; do packages+=("$package"); done < <(read_packages "$PACKAGES_DIR/pacman.txt")
        confirm pacman -S --needed "${packages[@]}"
        as_root pacman -S --needed --noconfirm "${packages[@]}"
    elif has xbps-install; then
        while IFS= read -r package; do packages+=("$package"); done < <(read_packages "$PACKAGES_DIR/xbps.txt")
        confirm xbps-install "${packages[@]}"
        as_root xbps-install -y "${packages[@]}"
    else
        {
            echo "Unsupported system. Install these yourself (Debian package names):"
            read_packages "$PACKAGES_DIR/apt.txt" | sed 's/^/  /'
            echo "Then run this again with --skip-platform."
        } >&2
        exit 1
    fi
}

install_rust_toolchain() {
    if ! has rustup; then
        echo "warning: rustup not found. Make sure the toolchain in rust-toolchain.toml is installed." >&2
        return 0
    fi
    # Newer versions of rustup don't install the toolchain on their own.
    if [[ "${SATELLITE_DRY_RUN:-0}" == "1" ]] || ! (cd "$SATELLITE_ROOT" && rustup show active-toolchain >/dev/null 2>&1); then
        (cd "$SATELLITE_ROOT" && satellite_run rustup toolchain install)
    fi
}

ensure_cargo_binstall() {
    if ! has cargo-binstall; then
        satellite_run cargo install --locked "cargo-binstall@$CARGO_BINSTALL_VERSION"
    fi
}

install_cargo_tools() {
    has cargo || [[ "${SATELLITE_DRY_RUN:-0}" == "1" ]] || satellite_die "cargo not found. Install Rust with rustup: https://rustup.rs"

    if ((skip_nextest == 0)) && ! has cargo-nextest; then
        ensure_cargo_binstall
        satellite_run cargo binstall --no-confirm "cargo-nextest@$CARGO_NEXTEST_VERSION"
    fi
    if ((skip_lints == 0)); then
        if ! has taplo; then
            ensure_cargo_binstall
            satellite_run cargo binstall --no-confirm taplo-cli
        fi
        # crown is always reinstalled, because it has to match the toolchain.
        # Installing from the repository root builds it with the pinned
        # toolchain, which has rustc-dev.
        (cd "$SATELLITE_ROOT" && satellite_run cargo install --path "$SATELLITE_ROOT/support/crown")
    fi
}

# check_python fails unless the Python that the build will use is 3.10 or
# newer. Stylo's build script runs $PYTHON3, or else `python3`, so that is the
# one checked. Keep the version in sync with src/script_bindings/build.rs.
check_python() {
    local python="${PYTHON3:-python3}"
    if ! "$python" --version >/dev/null 2>&1; then
        satellite_die "Python is required at build time by the WebIDL bindings generator and Stylo." \
            "Install Python 3.10 or newer as python3, or set PYTHON3."
    fi
    if ! "$python" -c 'import sys; sys.exit(sys.version_info < (3, 10))' >/dev/null 2>&1; then
        satellite_die "$python is $("$python" --version 2>&1), which is too old for the build." \
            "Install Python 3.10 or newer as python3, or set PYTHON3."
    fi
}

if ((skip_platform == 0)); then
    install_platform_packages
fi
# Before the long cargo installs, so that a missing Python is found early.
check_python
install_rust_toolchain
install_cargo_tools

echo "Bootstrap finished." >&2
