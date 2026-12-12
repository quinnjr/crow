/* Copyright (c) 2026 Joseph Quinn
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! An empty crate whose only job is to depend on cargo-husky, so that
//! `cargo test -p satellite-git-hooks` installs the git hooks in
//! `.cargo-husky/hooks` without building the engine.

// Marks the dev-dependency as used; its build script does the work.
#[cfg(test)]
use cargo_husky as _;
