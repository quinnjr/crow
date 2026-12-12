/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::cell::Cell;

use js::context::JSContext;
use js::rust::HandleObject;
use satellite_macros::dom_struct;
use stylo_atoms::Atom;

use crate::script::dom::bindings::codegen::Bindings::EventBinding::EventMethods;
use crate::script::dom::bindings::codegen::Bindings::PageTransitionEventBinding;
use crate::script::dom::bindings::codegen::Bindings::PageTransitionEventBinding::PageTransitionEventMethods;
use crate::script::dom::bindings::error::Fallible;
use crate::script::dom::bindings::inheritance::Castable;
use crate::script::dom::bindings::root::DomRoot;
use crate::script::dom::bindings::str::DOMString;
use crate::script::dom::event::Event;
use crate::script::dom::window::Window;
use crate::script_bindings::reflector::reflect_dom_object_with_proto;

/// <https://html.spec.whatwg.org/multipage/#pagetransitionevent>
#[dom_struct]
pub(crate) struct PageTransitionEvent {
    event: Event,
    persisted: Cell<bool>,
}

impl PageTransitionEvent {
    fn new_inherited() -> PageTransitionEvent {
        PageTransitionEvent {
            event: Event::new_inherited(),
            persisted: Cell::new(false),
        }
    }

    fn new_uninitialized(
        cx: &mut JSContext,
        window: &Window,
        proto: Option<HandleObject>,
    ) -> DomRoot<PageTransitionEvent> {
        reflect_dom_object_with_proto(
            cx,
            Box::new(PageTransitionEvent::new_inherited()),
            window,
            proto,
        )
    }

    pub(crate) fn new(
        cx: &mut JSContext,
        window: &Window,
        type_: Atom,
        bubbles: bool,
        cancelable: bool,
        persisted: bool,
    ) -> DomRoot<PageTransitionEvent> {
        Self::new_with_proto(cx, window, None, type_, bubbles, cancelable, persisted)
    }

    fn new_with_proto(
        cx: &mut JSContext,
        window: &Window,
        proto: Option<HandleObject>,
        type_: Atom,
        bubbles: bool,
        cancelable: bool,
        persisted: bool,
    ) -> DomRoot<PageTransitionEvent> {
        let ev = PageTransitionEvent::new_uninitialized(cx, window, proto);
        ev.persisted.set(persisted);
        {
            let event = ev.upcast::<Event>();
            event.init_event(type_, bubbles, cancelable);
        }
        ev
    }
}

impl PageTransitionEventMethods<crate::script::DomTypeHolder> for PageTransitionEvent {
    /// <https://html.spec.whatwg.org/multipage/#pagetransitionevent>
    fn Constructor(
        cx: &mut JSContext,
        window: &Window,
        proto: Option<HandleObject>,
        type_: DOMString,
        init: &PageTransitionEventBinding::PageTransitionEventInit,
    ) -> Fallible<DomRoot<PageTransitionEvent>> {
        Ok(PageTransitionEvent::new_with_proto(
            cx,
            window,
            proto,
            Atom::from(type_),
            init.parent.bubbles,
            init.parent.cancelable,
            init.persisted,
        ))
    }

    /// <https://html.spec.whatwg.org/multipage/#dom-pagetransitionevent-persisted>
    fn Persisted(&self) -> bool {
        self.persisted.get()
    }

    /// <https://dom.spec.whatwg.org/#dom-event-istrusted>
    fn IsTrusted(&self) -> bool {
        self.event.IsTrusted()
    }
}
