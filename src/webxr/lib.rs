/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! This crate defines the Rust implementation of WebXR for various devices.

#[cfg(not(any(target_os = "android", target_env = "ohos")))]
pub mod glwindow;

#[cfg(not(any(target_os = "android", target_env = "ohos")))]
pub mod headless;

#[cfg(all(feature = "webxr", target_os = "windows"))]
pub mod openxr;

pub mod inline;

pub mod surfman_layer_manager;
pub use surfman_layer_manager::{SurfmanGL, SurfmanLayerManager};

// cbindgen, which reads all of satellite for the C API, knows a type by the last
// segment of its path only. An alias that named the struct it aliases by the
// same name would look like an alias of itself, so the struct is renamed here.
use crate::webxr_api::MainThreadRegistry as GenericMainThreadRegistry;
pub type MainThreadRegistry = GenericMainThreadRegistry<surfman_layer_manager::SurfmanGL>;
pub type Discovery = Box<dyn crate::webxr_api::DiscoveryAPI<SurfmanGL>>;

pub(crate) mod gl_utils;

pub trait WebXrRegistry {
    /// Register services with a WebXR Registry.
    fn register(&self, _registry: &mut MainThreadRegistry) {}
}

#[cfg(all(feature = "webxr", target_os = "windows"))]
#[doc(hidden)]
#[allow(unused_imports)]
pub use crate::ext_string;
