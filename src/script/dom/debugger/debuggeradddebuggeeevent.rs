/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use js::context::JSContext;
use js::conversions::ToJSValConvertible;
use js::jsapi::{Heap, JSObject, Value};
use js::rust::MutableHandleObject;
use satellite_macros::dom_struct;

use crate::script::dom::bindings::codegen::Bindings::DebuggerAddDebuggeeEventBinding::DebuggerAddDebuggeeEventMethods;
use crate::script::dom::bindings::codegen::Bindings::EventBinding::Event_Binding::EventMethods;
use crate::script::dom::bindings::root::{Dom, DomRoot};
use crate::script::dom::event::Event;
use crate::script::dom::types::{GlobalScope, PipelineId};
use crate::script_bindings::domstring::TracedDOMString;
use crate::script_bindings::reflector::{DomObject, reflect_dom_object};
use crate::script_bindings::str::DOMString;

#[dom_struct]
/// Event for Rust → JS calls in [`crate::script::dom::debugger::debuggerglobalscope::DebuggerGlobalScope`].
pub(crate) struct DebuggerAddDebuggeeEvent {
    event: Event,
    #[ignore_malloc_size_of = "Measured by the JS engine"]
    global: Heap<*mut JSObject>,
    pipeline_id: Dom<PipelineId>,
    worker_id: Option<TracedDOMString>,
}

impl DebuggerAddDebuggeeEvent {
    pub(crate) fn new(
        cx: &mut JSContext,
        debugger_global: &GlobalScope,
        global: &GlobalScope,
        pipeline_id: &PipelineId,
        worker_id: Option<DOMString>,
    ) -> DomRoot<Self> {
        let result = Box::new(Self {
            event: Event::new_inherited(),
            global: Heap::default(),
            pipeline_id: Dom::from_ref(pipeline_id),
            worker_id: worker_id.map(|domstring| domstring.traced()),
        });
        let result = reflect_dom_object(cx, result, debugger_global);
        result.event.init_event("addDebuggee".into(), false, false);

        // Convert the debuggee global’s reflector to a Value, wrapping it from its originating realm (debuggee realm)
        // into the active realm (debugger realm) so that it can be passed across compartments.
        rooted!(&in(cx) let mut wrapped_global: Value);
        global.reflector().to_jsval(cx, wrapped_global.handle_mut());
        result.global.set(wrapped_global.to_object());

        result
    }
}

impl DebuggerAddDebuggeeEventMethods<crate::script::DomTypeHolder> for DebuggerAddDebuggeeEvent {
    // check-tidy: no specs after this line
    fn Global(&self, mut return_value: MutableHandleObject) {
        return_value.set(self.global.get());
    }

    fn PipelineId(
        &self,
    ) -> DomRoot<<crate::script::DomTypeHolder as crate::script_bindings::DomTypes>::PipelineId>
    {
        DomRoot::from_ref(&self.pipeline_id)
    }

    fn GetWorkerId(&self) -> Option<DOMString> {
        self.worker_id.clone().map(|domstring| domstring.root())
    }

    fn IsTrusted(&self) -> bool {
        self.event.IsTrusted()
    }
}
