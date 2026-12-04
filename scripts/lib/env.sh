#!/usr/bin/env bash
# Copyright (c) 2026 Joseph Quinn
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Shared setup for the scripts in `scripts/`. Source this file, don't run it.
#
# It finds the repository root, parses the flags the scripts have in common,
# and runs cargo with the manifest path and the feature set that the `crow`
# crate is built, linted and tested with.
#
# Set `CROW_DRY_RUN=1` to print the commands instead of running them.

# shellcheck shell=bash

CROW_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"

# The engine features that an embedder like servoshell turns on. Without them
# a large part of the engine is not built, linted or tested.
CROW_DEFAULT_FEATURES=(
    background_hang_monitor
    bluetooth
    default_web_features
    gamepad
    testbinding
    media-gstreamer
)

# The code style depends on several `rustfmt` options that are unstable. Stable
# `rustfmt` still accepts them when they are given on the command line.
CROW_RUSTFMT_ARGS=(
    --config unstable_features=true
    --config binop_separator=Back
    --config imports_granularity=Module
    --config group_imports=StdExternalCrate
)

# The TOML files that `taplo` formats, relative to the repository root. They
# are listed because `taplo` is very slow on macOS when it has to find them.
CROW_TOML_GLOBS=(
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

CROW_PROFILE_ARGS=()
CROW_FEATURE_ARGS=()
# The features the caller asked for, without the default ones or `crown`, for
# packages other than `crow`, which may not have the engine features.
CROW_EXTRA_FEATURES=()
# Every feature for the `crow` crate: the defaults, the caller's, and `crown`.
CROW_ENGINE_FEATURES=()
# The packages given with -p or --package.
CROW_PACKAGES=()
CROW_CARGO_ARGS=()
CROW_PROFILE_NAME="dev"
CROW_HAS_PACKAGE=0
CROW_USE_CROWN=0

CROW_COMMON_USAGE="Common options:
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

Anything else is passed to cargo. Cargo runs from the repository root, so that
it uses the pinned toolchain and .cargo/config.toml; relative paths in its
arguments are relative to the root. Set CROW_DRY_RUN=1 to print the commands
instead of running them."

crow_die() {
    printf 'error: %s\n' "$*" >&2
    exit 1
}

# crow_usage prints the calling script's `USAGE` text and the common options.
crow_usage() {
    printf '%s\n\n%s\n' "${USAGE:-Usage: $(basename "$0") [options] [cargo arguments]}" "$CROW_COMMON_USAGE"
}

# crow_parse_args "$@" reads the common flags. It fills CROW_PROFILE_ARGS,
# CROW_FEATURE_ARGS, CROW_EXTRA_FEATURES, CROW_ENGINE_FEATURES, CROW_PACKAGES and
# CROW_CARGO_ARGS, and sets CROW_PROFILE_NAME, CROW_HAS_PACKAGE and
# CROW_USE_CROWN.
crow_parse_args() {
    local media=1
    local extra_features=()
    local features=()
    local feature
    local package

    CROW_PROFILE_ARGS=()
    CROW_FEATURE_ARGS=()
    CROW_EXTRA_FEATURES=()
    CROW_ENGINE_FEATURES=()
    CROW_PACKAGES=()
    CROW_CARGO_ARGS=()
    CROW_PROFILE_NAME="dev"
    CROW_HAS_PACKAGE=0
    CROW_USE_CROWN=0

    while (($# > 0)); do
        case "$1" in
            -h | --help)
                crow_usage
                exit 0
                ;;
            -d | --dev)
                CROW_PROFILE_NAME="dev"
                CROW_PROFILE_ARGS=()
                ;;
            -r | --release)
                CROW_PROFILE_NAME="release"
                CROW_PROFILE_ARGS=(--release)
                ;;
            --profile)
                (($# >= 2)) || crow_die "--profile needs a profile name"
                CROW_PROFILE_NAME="$2"
                CROW_PROFILE_ARGS=(--profile "$2")
                shift
                ;;
            --profile=*)
                CROW_PROFILE_NAME="${1#--profile=}"
                CROW_PROFILE_ARGS=(--profile "$CROW_PROFILE_NAME")
                ;;
            --features)
                (($# >= 2)) || crow_die "--features needs a list of features"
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
                CROW_USE_CROWN=1
                ;;
            -p | --package)
                (($# >= 2)) || crow_die "$1 needs a package name"
                CROW_HAS_PACKAGE=1
                CROW_PACKAGES+=("$2")
                CROW_CARGO_ARGS+=("$1" "$2")
                shift
                ;;
            --package=*)
                CROW_HAS_PACKAGE=1
                CROW_PACKAGES+=("${1#--package=}")
                CROW_CARGO_ARGS+=("$1")
                ;;
            -p?*)
                # Cargo also takes the package joined to the flag, as -pNAME or
                # -p=NAME. Pass it on as `-p NAME`, the form the other scripts read.
                package="${1#-p}"
                package="${package#=}"
                CROW_HAS_PACKAGE=1
                CROW_PACKAGES+=("$package")
                CROW_CARGO_ARGS+=(-p "$package")
                ;;
            --)
                CROW_CARGO_ARGS+=("$@")
                break
                ;;
            *)
                CROW_CARGO_ARGS+=("$1")
                ;;
        esac
        shift
    done

    for feature in "${CROW_DEFAULT_FEATURES[@]}"; do
        if [[ "$feature" == "media-gstreamer" ]] && ((media == 0)); then
            continue
        fi
        CROW_ENGINE_FEATURES+=("$feature")
    done
    if ((${#extra_features[@]} > 0)); then
        CROW_ENGINE_FEATURES+=("${extra_features[@]}")
        CROW_EXTRA_FEATURES+=("${extra_features[@]}")
    fi

    if ((CROW_USE_CROWN == 1)); then
        if [[ -n "${CARGO_BUILD_RUSTC:-}" && "$CARGO_BUILD_RUSTC" != "crown" ]]; then
            crow_die "--use-crown was given, but CARGO_BUILD_RUSTC is already set to" \
                "\`$CARGO_BUILD_RUSTC\`. Use only one of them."
        fi
        export CARGO_BUILD_RUSTC=crown
        # Changing the compiler does not make cargo rebuild, so a feature is
        # used to invalidate its caches and lint again.
        # See https://github.com/servo/servo/issues/35072#issuecomment-2600749483
        CROW_ENGINE_FEATURES+=(crown)
    fi

    # With -p, features can only be given for the `crow` crate, as
    # crow/<feature>, and only when it is one of the packages. Other packages
    # may not have the engine features or `crown`, so they get only the
    # caller's, as with mach. --use-crown still compiles them with crown.
    if ((CROW_HAS_PACKAGE == 0)); then
        features=("${CROW_ENGINE_FEATURES[@]}")
    elif crow_has_crow "${CROW_PACKAGES[@]}"; then
        # A feature that already names its crate, like servo-script/foo, is
        # passed as it is.
        for feature in "${CROW_ENGINE_FEATURES[@]}"; do
            if [[ "$feature" == */* ]]; then
                features+=("$feature")
            else
                features+=("crow/$feature")
            fi
        done
    elif ((${#CROW_EXTRA_FEATURES[@]} > 0)); then
        features=("${CROW_EXTRA_FEATURES[@]}")
    fi

    if ((${#features[@]} > 0)); then
        CROW_FEATURE_ARGS=(--features "${features[*]}")
    fi
}

# crow_has_crow PACKAGE... tells whether `crow` is one of the packages.
crow_has_crow() {
    local package
    for package in "$@"; do
        [[ "$package" == "crow" ]] && return 0
    done
    return 1
}

# crow_setup_env exports the environment that builds and tests need.
crow_setup_env() {
    local gstreamer="/Library/Frameworks/GStreamer.framework/Versions/1.0"

    # Suppress known false positives when sanitizing for memory leaks.
    export LSAN_OPTIONS="${LSAN_OPTIONS:-}:suppressions=$CROW_ROOT/support/suppressed_leaks_for_asan.txt"

    # On macOS GStreamer's `pkg-config` has to come before any other one, and
    # the unit tests load dylibs from the GStreamer distribution.
    if [[ "$(uname -s)" == "Darwin" && -d "$gstreamer" ]]; then
        export PATH="$gstreamer/bin:$PATH"
        export DYLD_FALLBACK_LIBRARY_PATH="$gstreamer/lib${DYLD_FALLBACK_LIBRARY_PATH:+:$DYLD_FALLBACK_LIBRARY_PATH}"
    fi
}

# crow_run COMMAND [ARGS...] runs a command and returns its exit status. With
# CROW_DRY_RUN=1 it prints the command on one line, quoted for the shell.
crow_run() {
    if [[ "${CROW_DRY_RUN:-0}" == "1" ]]; then
        printf '%q ' "$@"
        printf '\n'
        return 0
    fi
    "$@"
}

# crow_cargo SUBCOMMAND [EXTRA...] runs a cargo subcommand on the `crow` crate
# with the parsed profile, features and pass-through arguments. EXTRA comes
# last. It runs from the repository root: rustup and cargo find
# rust-toolchain.toml and .cargo/config.toml from the working directory, not
# from the manifest path.
crow_cargo() {
    local subcommand="$1"
    shift
    local command=(cargo "$subcommand")
    local arg has_manifest=0

    if ((${#CROW_CARGO_ARGS[@]} > 0)); then
        for arg in "${CROW_CARGO_ARGS[@]}"; do
            case "$arg" in
                --) break ;;
                --manifest-path | --manifest-path=*) has_manifest=1 ;;
            esac
        done
    fi
    if ((has_manifest == 0)); then
        command+=(--manifest-path "$CROW_ROOT/src/servo/Cargo.toml")
    fi
    if ((${#CROW_PROFILE_ARGS[@]} > 0)); then
        command+=("${CROW_PROFILE_ARGS[@]}")
    fi
    if ((${#CROW_FEATURE_ARGS[@]} > 0)); then
        command+=("${CROW_FEATURE_ARGS[@]}")
    fi
    if ((${#CROW_CARGO_ARGS[@]} > 0)); then
        command+=("${CROW_CARGO_ARGS[@]}")
    fi
    if (($# > 0)); then
        command+=("$@")
    fi
    (cd "$CROW_ROOT" && crow_run "${command[@]}")
}
