/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

#![deny(unsafe_code)]
#![doc = "The script crate contains all matters DOM."]

#[macro_use]
mod tasks;

pub(crate) mod browsing_context;
pub(crate) mod conversions;
mod css;
mod fetch;
#[macro_use]
mod dom;
pub(crate) use dom::canvas_context;
mod drag;
mod engine;
mod event_loop;
pub mod layout_dom;
pub(crate) mod messaging;
pub(crate) mod mime;
mod navigation;
mod realms;
mod routed_promise;
mod runtime;
mod scripting;
mod sharedworker_host;
mod sharedworker_manager;
pub mod test;
mod unminify;
mod url;
mod window_named_properties;
mod xpath;

pub use event_loop::script_thread::ScriptThread;

pub(crate) use crate::script::dom::bindings::codegen::DomTypeHolder::DomTypeHolder;
pub(crate) use crate::script::dom::bindings::trace::JSTraceable;
pub use crate::script::dom::html::form_controls::input_type::submit_input_type::DEFAULT_SUBMIT_VALUE as HTML_INPUT_TYPE_SUBMIT_DEFAULT_VALUE;
pub use crate::script::dom::serviceworker::serviceworker_manager::ServiceWorkerManager;
pub use crate::script::engine::handle::JSEngineSetup;
pub use crate::script::engine::init::init;
pub(crate) use crate::script_bindings::DomTypes;
#[doc(hidden)]
#[allow(unused_imports)]
pub use crate::{
    make_atomic_setter, make_bool_getter, make_bool_setter, make_clamped_uint_setter,
    make_dimension_setter, make_dimension_uint_getter, make_dimension_uint_setter,
    make_form_action_getter, make_getter, make_int_getter, make_int_setter, make_labels_getter,
    make_legacy_color_setter, make_limited_int_setter, make_limited_uint_setter,
    make_nonzero_dimension_setter, make_setter, make_uint_getter, make_uint_setter,
    make_url_getter, make_url_setter, maplike, native_fn, native_raw_obj_fn, setlike,
};
