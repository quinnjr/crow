/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use js::context::JSContext;
use satellite_macros::dom_struct;

use crate::script::dom::bindings::codegen::Bindings::DebuggerEvalEventBinding::DebuggerEvalEventMethods;
use crate::script::dom::bindings::codegen::Bindings::EventBinding::Event_Binding::EventMethods;
use crate::script::dom::bindings::root::{Dom, DomRoot};
use crate::script::dom::event::Event;
use crate::script::dom::types::{GlobalScope, PipelineId};
use crate::script_bindings::domstring::TracedDOMString;
use crate::script_bindings::reflector::reflect_dom_object;
use crate::script_bindings::str::DOMString;

#[dom_struct]
/// Event for Rust → JS calls in [`crate::script::dom::debugger::debuggerglobalscope::DebuggerGlobalScope`].
pub(crate) struct DebuggerEvalEvent {
    event: Event,
    code: TracedDOMString,
    pipeline_id: Dom<PipelineId>,
    worker_id: Option<TracedDOMString>,
    frame_actor_id: Option<TracedDOMString>,
    eager: bool,
}

impl DebuggerEvalEvent {
    pub(crate) fn new(
        cx: &mut JSContext,
        debugger_global: &GlobalScope,
        code: DOMString,
        pipeline_id: &PipelineId,
        worker_id: Option<DOMString>,
        frame_actor_id: Option<DOMString>,
        eager: bool,
    ) -> DomRoot<Self> {
        let result = Box::new(Self {
            event: Event::new_inherited(),
            code: code.traced(),
            pipeline_id: Dom::from_ref(pipeline_id),
            worker_id: worker_id.map(|domstring| domstring.traced()),
            frame_actor_id: frame_actor_id.map(|domstring| domstring.traced()),
            eager,
        });
        let result = reflect_dom_object(cx, result, debugger_global);
        result.event.init_event("eval".into(), false, false);

        result
    }
}

impl DebuggerEvalEventMethods<crate::script::DomTypeHolder> for DebuggerEvalEvent {
    // check-tidy: no specs after this line
    fn Code(&self) -> DOMString {
        self.code.clone().root()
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

    fn GetFrameActorId(&self) -> Option<DOMString> {
        self.frame_actor_id
            .clone()
            .map(|domstring| domstring.root())
    }

    fn Eager(&self) -> bool {
        self.eager
    }

    fn IsTrusted(&self) -> bool {
        self.event.IsTrusted()
    }
}
