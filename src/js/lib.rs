/* Copyright (c) 2026 Joseph Quinn
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The `js` crate that Satellite's DOM is written against, with no engine behind it.
//!
//! This is a spike: SpiderMonkey (`mozjs`) is gone, and every function that
//! used to call into it is a `todo!()` named after the JSAPI entry point. What
//! is left is the part that was always Rust: value tagging, handles, rooting,
//! and the type definitions the generated DOM bindings need.
//!
//! `sys/jsapi.rs` and `sys/gluebindings.rs` hold the `todo!()` bodies. Each one
//! is an entry point that Spacey has to provide, or that its callers have to
//! stop needing. The [`spacey`] module is the engine that replaces them.

#![allow(
    non_upper_case_globals,
    non_camel_case_types,
    non_snake_case,
    unused_imports,
    unused_unsafe,
    unpredictable_function_pointer_comparisons,
    unstable_name_collisions,
    clippy::all
)]
#![cfg_attr(feature = "crown", feature(register_tool))]
#![cfg_attr(feature = "crown", register_tool(crown))]

pub mod jsapi {
    // Resolve ambiguous imports
    pub use crate::sys::jsapi::JS::Scalar::Type;
    pub use crate::sys::jsapi::JS::detail::*;
    pub use crate::sys::jsapi::JS::shadow::Object;
    pub use crate::sys::jsapi::JS::{FrontendContext, MemoryUse, *};
    pub use crate::sys::jsapi::glue::*;
    pub use crate::sys::jsapi::js::detail::*;
    pub use crate::sys::jsapi::js::{detail, *};
    pub use crate::sys::jsapi::mozilla::MallocSizeOf;
    pub use crate::sys::jsapi::*;
}

#[macro_use]
pub mod rust;

pub mod cell;
mod consts;
pub mod context;
pub mod conversions;
pub mod error;
pub mod gc;
pub mod offthread;
pub mod panic;
pub mod realm;
#[doc(hidden)]
pub mod sys;
pub mod typedarray;

pub use crate::consts::*;
pub use crate::sys::jsval::{JS_ARGV, JS_CALLEE};
pub use crate::sys::{glue, jsid, jsval};

/// The Spacey engine and its Satellite integration layer.
pub mod spacey {
    pub use spacey_satellite as engine;
    pub use spacey_satellite::bindings::*;

    /// The name Satellite reports for this engine in logs and diagnostics.
    pub const ENGINE_NAME: &str = "Spacey";
}
