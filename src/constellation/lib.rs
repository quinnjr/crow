/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

#![deny(unsafe_code)]
#![deny(clippy::unwrap_used)]
#![deny(clippy::panic)]

#[macro_use]
mod tracing;

mod broadcastchannel;
mod browsingcontext;
// satellite mounts this file as a module of the same name.
#[allow(clippy::module_inception)]
mod constellation;
mod constellation_webview;
mod embedder;
mod event_loop;
mod logging;
mod pipeline;
#[cfg(feature = "multiprocess")]
mod process_manager;
#[cfg(feature = "multiprocess")]
mod sandboxing;
mod screenshot_readiness_request;
mod serviceworker;
mod session_history;
mod sharedworker;

pub use crate::constellation::constellation::{Constellation, InitialConstellationState};
pub use crate::constellation::embedder::ConstellationToEmbedderMsg;
pub use crate::constellation::event_loop::EventLoop;
#[cfg(feature = "multiprocess")]
pub use crate::constellation::event_loop::NewScriptEventLoopProcessInfo;
pub use crate::constellation::logging::{FromEmbedderLogger, FromScriptLogger};
#[cfg(feature = "multiprocess")]
pub use crate::constellation::sandboxing::{UnprivilegedContent, content_process_sandbox_profile};
