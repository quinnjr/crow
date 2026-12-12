/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::fmt::Debug;

use js::context::JSContext;
use satellite_macros::dom_struct;

use crate::script::dom::bindings::codegen::Bindings::DebuggerFrameEventBinding::DebuggerFrameEventMethods;
use crate::script::dom::bindings::codegen::Bindings::EventBinding::Event_Binding::EventMethods;
use crate::script::dom::bindings::root::{Dom, DomRoot};
use crate::script::dom::event::Event;
use crate::script::dom::types::{GlobalScope, PipelineId};
use crate::script_bindings::reflector::reflect_dom_object;

#[dom_struct]
/// Event for Rust → JS calls in [`crate::script::dom::debugger::debuggerglobalscope::DebuggerGlobalScope`].
pub(crate) struct DebuggerFrameEvent {
    event: Event,
    pipeline_id: Dom<PipelineId>,
    start: u32,
    count: u32,
}

impl DebuggerFrameEvent {
    pub(crate) fn new(
        cx: &mut JSContext,
        debugger_global: &GlobalScope,
        pipeline_id: &PipelineId,
        start: u32,
        count: u32,
    ) -> DomRoot<Self> {
        let result = Box::new(Self {
            event: Event::new_inherited(),
            pipeline_id: Dom::from_ref(pipeline_id),
            start,
            count,
        });
        let result = reflect_dom_object(cx, result, debugger_global);
        result.event.init_event("frames".into(), false, false);

        result
    }
}

impl DebuggerFrameEventMethods<crate::script::DomTypeHolder> for DebuggerFrameEvent {
    // check-tidy: no specs after this line
    fn PipelineId(
        &self,
    ) -> DomRoot<<crate::script::DomTypeHolder as crate::script_bindings::DomTypes>::PipelineId>
    {
        DomRoot::from_ref(&self.pipeline_id)
    }

    fn Start(&self) -> u32 {
        self.start
    }

    fn Count(&self) -> u32 {
        self.count
    }

    fn IsTrusted(&self) -> bool {
        self.event.IsTrusted()
    }
}

impl Debug for DebuggerFrameEvent {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DebuggerFrameEvent").finish()
    }
}
