#!/usr/bin/env bash
# Copyright (c) 2026 Joseph Quinn
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Shared setup for the scripts in `scripts/`. Source this file, don't run it.
#
# It finds the repository root, parses the flags the scripts have in common,
# and runs cargo with the manifest path and the feature set that the `satellite`
# crate is built, linted and tested with.
#
# Set `SATELLITE_DRY_RUN=1` to print the commands instead of running them.

# shellcheck shell=bash

SATELLITE_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"

# The engine features that an embedder like servoshell turns on. Without them
# a large part of the engine is not built, linted or tested.
SATELLITE_DEFAULT_FEATURES=(
    background_hang_monitor
    bluetooth
    default_web_features
    gamepad
    testbinding
    media-gstreamer
)

# The code style depends on several `rustfmt` options that are unstable. Stable
# `rustfmt` still accepts them when they are given on the command line.
SATELLITE_RUSTFMT_ARGS=(
    --config unstable_features=true
    --config binop_separator=Back
    --config imports_granularity=Module
    --config group_imports=StdExternalCrate
)

# The TOML files that `taplo` formats, relative to the repository root. They
# are listed because `taplo` is very slow on macOS when it has to find them.
SATELLITE_TOML_GLOBS=(
    '*.toml'
    '.cargo/*.toml'
    'fuzz/*.toml'
    'chrome/*.toml'
    'src/*/*.toml'
    'src/*/*/*.toml'
    'src/media/backends/*/*.toml'
    'src/media/*/*/*/*.toml'
    'support/*/*.toml'
    'tests/unit/*/*.toml'
)

SATELLITE_PROFILE_ARGS=()
SATELLITE_FEATURE_ARGS=()
# The features the caller asked for, without the default ones or `crown`, for
# packages other than `satellite`, which may not have the engine features.
SATELLITE_EXTRA_FEATURES=()
# Every feature for the `satellite` crate: the defaults, the caller's, and `crown`.
SATELLITE_ENGINE_FEATURES=()
# The packages given with -p or --package.
SATELLITE_PACKAGES=()
SATELLITE_CARGO_ARGS=()
SATELLITE_PROFILE_NAME="dev"
SATELLITE_HAS_PACKAGE=0
SATELLITE_USE_CROWN=0

SATELLITE_COMMON_USAGE="Common options:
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

Anything else is passed to cargo. Cargo runs from the repository root, so that
it uses the pinned toolchain and .cargo/config.toml; relative paths in its
arguments are relative to the root. Set SATELLITE_DRY_RUN=1 to print the commands
instead of running them."

satellite_die() {
    printf 'error: %s\n' "$*" >&2
    exit 1
}

# satellite_usage prints the calling script's `USAGE` text and the common options.
satellite_usage() {
    printf '%s\n\n%s\n' "${USAGE:-Usage: $(basename "$0") [options] [cargo arguments]}" "$SATELLITE_COMMON_USAGE"
}

# satellite_parse_args "$@" reads the common flags. It fills SATELLITE_PROFILE_ARGS,
# SATELLITE_FEATURE_ARGS, SATELLITE_EXTRA_FEATURES, SATELLITE_ENGINE_FEATURES, SATELLITE_PACKAGES and
# SATELLITE_CARGO_ARGS, and sets SATELLITE_PROFILE_NAME, SATELLITE_HAS_PACKAGE and
# SATELLITE_USE_CROWN.
satellite_parse_args() {
    local media=1
    local extra_features=()
    local features=()
    local feature
    local package

    SATELLITE_PROFILE_ARGS=()
    SATELLITE_FEATURE_ARGS=()
    SATELLITE_EXTRA_FEATURES=()
    SATELLITE_ENGINE_FEATURES=()
    SATELLITE_PACKAGES=()
    SATELLITE_CARGO_ARGS=()
    SATELLITE_PROFILE_NAME="dev"
    SATELLITE_HAS_PACKAGE=0
    SATELLITE_USE_CROWN=0

    while (($# > 0)); do
        case "$1" in
            -h | --help)
                satellite_usage
                exit 0
                ;;
            -d | --dev)
                SATELLITE_PROFILE_NAME="dev"
                SATELLITE_PROFILE_ARGS=()
                ;;
            -r | --release)
                SATELLITE_PROFILE_NAME="release"
                SATELLITE_PROFILE_ARGS=(--release)
                ;;
            --profile)
                (($# >= 2)) || satellite_die "--profile needs a profile name"
                SATELLITE_PROFILE_NAME="$2"
                SATELLITE_PROFILE_ARGS=(--profile "$2")
                shift
                ;;
            --profile=*)
                SATELLITE_PROFILE_NAME="${1#--profile=}"
                SATELLITE_PROFILE_ARGS=(--profile "$SATELLITE_PROFILE_NAME")
                ;;
            --features)
                (($# >= 2)) || satellite_die "--features needs a list of features"
                # Splitting on spaces is intended: the list is space-separated.
                # shellcheck disable=SC2206
                extra_features+=($2)
                shift
                ;;
            --features=*)
                # shellcheck disable=SC2206
                extra_features+=(${1#--features=})
                ;;
            --no-media)
                media=0
                ;;
            --use-crown)
                SATELLITE_USE_CROWN=1
                ;;
            -p | --package)
                (($# >= 2)) || satellite_die "$1 needs a package name"
                SATELLITE_HAS_PACKAGE=1
                SATELLITE_PACKAGES+=("$2")
                SATELLITE_CARGO_ARGS+=("$1" "$2")
                shift
                ;;
            --package=*)
                SATELLITE_HAS_PACKAGE=1
                SATELLITE_PACKAGES+=("${1#--package=}")
                SATELLITE_CARGO_ARGS+=("$1")
                ;;
            -p?*)
                # Cargo also takes the package joined to the flag, as -pNAME or
                # -p=NAME. Pass it on as `-p NAME`, the form the other scripts read.
                package="${1#-p}"
                package="${package#=}"
                SATELLITE_HAS_PACKAGE=1
                SATELLITE_PACKAGES+=("$package")
                SATELLITE_CARGO_ARGS+=(-p "$package")
                ;;
            --)
                SATELLITE_CARGO_ARGS+=("$@")
                break
                ;;
            *)
                SATELLITE_CARGO_ARGS+=("$1")
                ;;
        esac
        shift
    done

    for feature in "${SATELLITE_DEFAULT_FEATURES[@]}"; do
        if [[ "$feature" == "media-gstreamer" ]] && ((media == 0)); then
            continue
        fi
        SATELLITE_ENGINE_FEATURES+=("$feature")
    done
    if ((${#extra_features[@]} > 0)); then
        SATELLITE_ENGINE_FEATURES+=("${extra_features[@]}")
        SATELLITE_EXTRA_FEATURES+=("${extra_features[@]}")
    fi

    if ((SATELLITE_USE_CROWN == 1)); then
        if [[ -n "${CARGO_BUILD_RUSTC:-}" && "$CARGO_BUILD_RUSTC" != "crown" ]]; then
            satellite_die "--use-crown was given, but CARGO_BUILD_RUSTC is already set to" \
                "\`$CARGO_BUILD_RUSTC\`. Use only one of them."
        fi
        export CARGO_BUILD_RUSTC=crown
        # Changing the compiler does not make cargo rebuild, so a feature is
        # used to invalidate its caches and lint again.
        # See https://github.com/servo/servo/issues/35072#issuecomment-2600749483
        SATELLITE_ENGINE_FEATURES+=(crown)
    fi

    # With -p, features can only be given for the `satellite` crate, as
    # satellite/<feature>, and only when it is one of the packages. Other packages
    # may not have the engine features or `crown`, so they get only the
    # caller's, as with mach. --use-crown still compiles them with crown.
    if ((SATELLITE_HAS_PACKAGE == 0)); then
        features=("${SATELLITE_ENGINE_FEATURES[@]}")
    elif satellite_has_satellite "${SATELLITE_PACKAGES[@]}"; then
        # A feature that already names its crate, like stylo/foo, is
        # passed as it is.
        for feature in "${SATELLITE_ENGINE_FEATURES[@]}"; do
            if [[ "$feature" == */* ]]; then
                features+=("$feature")
            else
                features+=("satellite/$feature")
            fi
        done
    elif ((${#SATELLITE_EXTRA_FEATURES[@]} > 0)); then
        features=("${SATELLITE_EXTRA_FEATURES[@]}")
    fi

    if ((${#features[@]} > 0)); then
        SATELLITE_FEATURE_ARGS=(--features "${features[*]}")
    fi
}

# satellite_has_satellite PACKAGE... tells whether `satellite` is one of the packages.
satellite_has_satellite() {
    local package
    for package in "$@"; do
        [[ "$package" == "satellite" ]] && return 0
    done
    return 1
}

# satellite_setup_env exports the environment that builds and tests need.
satellite_setup_env() {
    local gstreamer="/Library/Frameworks/GStreamer.framework/Versions/1.0"

    # Suppress known false positives when sanitizing for memory leaks.
    export LSAN_OPTIONS="${LSAN_OPTIONS:-}:suppressions=$SATELLITE_ROOT/support/suppressed_leaks_for_asan.txt"

    # On macOS GStreamer's `pkg-config` has to come before any other one, and
    # the unit tests load dylibs from the GStreamer distribution.
    if [[ "$(uname -s)" == "Darwin" && -d "$gstreamer" ]]; then
        export PATH="$gstreamer/bin:$PATH"
        export DYLD_FALLBACK_LIBRARY_PATH="$gstreamer/lib${DYLD_FALLBACK_LIBRARY_PATH:+:$DYLD_FALLBACK_LIBRARY_PATH}"
    fi
}

# satellite_run COMMAND [ARGS...] runs a command and returns its exit status. With
# SATELLITE_DRY_RUN=1 it prints the command on one line, quoted for the shell.
satellite_run() {
    if [[ "${SATELLITE_DRY_RUN:-0}" == "1" ]]; then
        printf '%q ' "$@"
        printf '\n'
        return 0
    fi
    "$@"
}

# satellite_cargo SUBCOMMAND [EXTRA...] runs a cargo subcommand on the `satellite` crate
# with the parsed profile, features and pass-through arguments. EXTRA comes
# last. It runs from the repository root: rustup and cargo find
# rust-toolchain.toml and .cargo/config.toml from the working directory, not
# from the manifest path.
satellite_cargo() {
    local subcommand="$1"
    shift
    local command=(cargo "$subcommand")
    local arg has_manifest=0

    if ((${#SATELLITE_CARGO_ARGS[@]} > 0)); then
        for arg in "${SATELLITE_CARGO_ARGS[@]}"; do
            case "$arg" in
                --) break ;;
                --manifest-path | --manifest-path=*) has_manifest=1 ;;
            esac
        done
    fi
    if ((has_manifest == 0)); then
        command+=(--manifest-path "$SATELLITE_ROOT/src/servo/Cargo.toml")
    fi
    if ((${#SATELLITE_PROFILE_ARGS[@]} > 0)); then
        command+=("${SATELLITE_PROFILE_ARGS[@]}")
    fi
    if ((${#SATELLITE_FEATURE_ARGS[@]} > 0)); then
        command+=("${SATELLITE_FEATURE_ARGS[@]}")
    fi
    if ((${#SATELLITE_CARGO_ARGS[@]} > 0)); then
        command+=("${SATELLITE_CARGO_ARGS[@]}")
    fi
    if (($# > 0)); then
        command+=("$@")
    fi
    (cd "$SATELLITE_ROOT" && satellite_run "${command[@]}")
}
