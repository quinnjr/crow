/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::fmt::Debug;

use js::context::JSContext;
use satellite_macros::dom_struct;

use crate::script::dom::bindings::codegen::Bindings::DebuggerResumeEventBinding::DebuggerResumeEventMethods;
use crate::script::dom::bindings::codegen::Bindings::EventBinding::Event_Binding::EventMethods;
use crate::script::dom::bindings::root::DomRoot;
use crate::script::dom::event::Event;
use crate::script::dom::types::GlobalScope;
use crate::script_bindings::domstring::TracedDOMString;
use crate::script_bindings::reflector::reflect_dom_object;
use crate::script_bindings::str::DOMString;

#[dom_struct]
/// Event for Rust → JS calls in [`crate::script::dom::debugger::debuggerglobalscope::DebuggerGlobalScope`].
pub(crate) struct DebuggerResumeEvent {
    event: Event,
    resume_limit_type: Option<TracedDOMString>,
    frame_actor_id: Option<TracedDOMString>,
}

impl DebuggerResumeEvent {
    pub(crate) fn new(
        cx: &mut JSContext,
        debugger_global: &GlobalScope,
        resume_limit_type: Option<DOMString>,
        frame_actor_id: Option<DOMString>,
    ) -> DomRoot<Self> {
        let result = Box::new(Self {
            event: Event::new_inherited(),
            resume_limit_type: resume_limit_type.map(|domstring| domstring.traced()),
            frame_actor_id: frame_actor_id.map(|domstring| domstring.traced()),
        });
        let result = reflect_dom_object(cx, result, debugger_global);
        result.event.init_event("resume".into(), false, false);

        result
    }
}

impl DebuggerResumeEventMethods<crate::script::DomTypeHolder> for DebuggerResumeEvent {
    // check-tidy: no specs after this line
    fn IsTrusted(&self) -> bool {
        self.event.IsTrusted()
    }

    fn GetResumeLimitType(&self) -> Option<DOMString> {
        self.resume_limit_type
            .clone()
            .map(|domstring| domstring.root())
    }

    fn GetFrameActorID(&self) -> Option<DOMString> {
        self.frame_actor_id
            .clone()
            .map(|domstring| domstring.root())
    }
}

impl Debug for DebuggerResumeEvent {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DebuggerResumeEvent").finish()
    }
}
