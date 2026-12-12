/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::cell::Cell;

use js::context::JSContext;
use js::rust::HandleObject;
use satellite_macros::dom_struct;
use stylo_atoms::Atom;

use crate::script::dom::bindings::codegen::Bindings::EventBinding::EventMethods;
use crate::script::dom::bindings::codegen::Bindings::MediaQueryListEventBinding::{
    MediaQueryListEventInit, MediaQueryListEventMethods,
};
use crate::script::dom::bindings::error::Fallible;
use crate::script::dom::bindings::inheritance::Castable;
use crate::script::dom::bindings::root::DomRoot;
use crate::script::dom::bindings::str::DOMString;
use crate::script::dom::event::Event;
use crate::script::dom::globalscope::GlobalScope;
use crate::script::dom::window::Window;
use crate::script_bindings::domstring::TracedDOMString;
use crate::script_bindings::reflector::reflect_dom_object_with_proto;

// https://drafts.csswg.org/cssom-view/#dom-mediaquerylistevent-mediaquerylistevent
#[dom_struct]
pub(crate) struct MediaQueryListEvent {
    event: Event,
    media: TracedDOMString,
    matches: Cell<bool>,
}

impl MediaQueryListEvent {
    fn new_initialized(
        cx: &mut JSContext,
        global: &GlobalScope,
        proto: Option<HandleObject>,
        media: DOMString,
        matches: bool,
    ) -> DomRoot<MediaQueryListEvent> {
        let ev = Box::new(MediaQueryListEvent {
            event: Event::new_inherited(),
            media: media.traced(),
            matches: Cell::new(matches),
        });
        reflect_dom_object_with_proto(cx, ev, global, proto)
    }

    pub(crate) fn new(
        cx: &mut JSContext,
        global: &GlobalScope,
        type_: Atom,
        bubbles: bool,
        cancelable: bool,
        media: DOMString,
        matches: bool,
    ) -> DomRoot<MediaQueryListEvent> {
        Self::new_with_proto(cx, global, None, type_, bubbles, cancelable, media, matches)
    }

    #[expect(clippy::too_many_arguments)]
    fn new_with_proto(
        cx: &mut JSContext,
        global: &GlobalScope,
        proto: Option<HandleObject>,
        type_: Atom,
        bubbles: bool,
        cancelable: bool,
        media: DOMString,
        matches: bool,
    ) -> DomRoot<MediaQueryListEvent> {
        let ev = MediaQueryListEvent::new_initialized(cx, global, proto, media, matches);
        {
            let event = ev.upcast::<Event>();
            event.init_event(type_, bubbles, cancelable);
        }
        ev
    }
}

impl MediaQueryListEventMethods<crate::script::DomTypeHolder> for MediaQueryListEvent {
    /// <https://drafts.csswg.org/cssom-view/#dom-mediaquerylistevent-mediaquerylistevent>
    fn Constructor(
        cx: &mut JSContext,
        window: &Window,
        proto: Option<HandleObject>,
        type_: DOMString,
        init: &MediaQueryListEventInit,
    ) -> Fallible<DomRoot<MediaQueryListEvent>> {
        Ok(MediaQueryListEvent::new_with_proto(
            cx,
            window.as_global_scope(),
            proto,
            Atom::from(type_),
            init.parent.bubbles,
            init.parent.cancelable,
            init.media.clone(),
            init.matches,
        ))
    }

    /// <https://drafts.csswg.org/cssom-view/#dom-mediaquerylistevent-media>
    fn Media(&self) -> DOMString {
        self.media.clone().root()
    }

    /// <https://drafts.csswg.org/cssom-view/#dom-mediaquerylistevent-matches>
    fn Matches(&self) -> bool {
        self.matches.get()
    }

    /// <https://dom.spec.whatwg.org/#dom-event-istrusted>
    fn IsTrusted(&self) -> bool {
        self.upcast::<Event>().IsTrusted()
    }
}
