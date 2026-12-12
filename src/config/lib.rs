/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! This crate provides two mechanisms for configuring the behaviour of the Servo engine.
//!  - The [`opts`] module exposes a set of global flags that are initialized once
//!    and cannot be changed at runtime.
//!  - The [`prefs`] module provides a mechanism to get and set global preference
//!    values that can be changed at runtime.

#![deny(unsafe_code)]

// The paths are those rustc finds on its own. cbindgen, which reads these
// modules for the C API, looks for the modules of a file that satellite mounts with
// #[path] in the wrong directory unless they say where they are.
#[path = "opts.rs"]
pub mod opts;
#[path = "pref_util.rs"]
pub mod pref_util;
#[path = "prefs.rs"]
pub mod prefs;

#[doc(hidden)]
#[allow(unused_imports)]
pub use crate::pref;
