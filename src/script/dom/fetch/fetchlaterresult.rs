/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use js::context::JSContext;
use satellite_macros::dom_struct;

use crate::script::dom::bindings::codegen::Bindings::FetchLaterResultBinding::FetchLaterResultMethods;
use crate::script::dom::bindings::reflector::DomGlobal;
use crate::script::dom::bindings::root::DomRoot;
use crate::script::dom::window::Window;
use crate::script::fetch::fetch::DeferredFetchRecordId;
use crate::script_bindings::reflector::{Reflector, reflect_dom_object};

/// <https://fetch.spec.whatwg.org/#fetchlaterresult>
#[dom_struct]
pub(crate) struct FetchLaterResult {
    reflector_: Reflector,

    /// <https://fetch.spec.whatwg.org/#fetchlaterresult-activated-getter-steps>
    #[no_trace]
    deferred_record_id: DeferredFetchRecordId,
}

impl FetchLaterResult {
    fn new_inherited(deferred_record_id: DeferredFetchRecordId) -> FetchLaterResult {
        FetchLaterResult {
            reflector_: Reflector::new(),
            deferred_record_id,
        }
    }

    pub(crate) fn new(
        cx: &mut JSContext,
        window: &Window,
        deferred_record_id: DeferredFetchRecordId,
    ) -> DomRoot<FetchLaterResult> {
        reflect_dom_object(
            cx,
            Box::new(FetchLaterResult::new_inherited(deferred_record_id)),
            window,
        )
    }
}

impl FetchLaterResultMethods<crate::script::DomTypeHolder> for FetchLaterResult {
    /// <https://fetch.spec.whatwg.org/#dom-fetchlaterresult-activated>
    fn Activated(&self) -> bool {
        // The activated getter steps are to return the result of running this’s activated getter steps.
        self.global()
            .fetch_group()
            .deferred_fetch_record_for_id(&self.deferred_record_id)
            .activated_getter_steps()
    }
}
