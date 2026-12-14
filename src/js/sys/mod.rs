/* Copyright (c) 2026 Joseph Quinn
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The Rust half of the JavaScript engine bindings, without the engine.

pub mod glue;
pub mod jsgc;
pub mod jsid;
mod jsimpls;
pub mod jsval;
pub mod trace;

pub use self::generated::root as jsapi;

#[doc(hidden)]
#[allow(dead_code, unnecessary_transmutes, unused_variables)]
mod generated {
    include!("jsapi.rs");
}
