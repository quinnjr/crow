/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use js::rust::HandleObject;
use satellite_macros::dom_struct;
use stylo_atoms::Atom;

use crate::script::dom::bindings::codegen::Bindings::EventBinding::Event_Binding::EventMethods;
use crate::script::dom::bindings::codegen::Bindings::RTCTrackEventBinding::{
    self, RTCTrackEventMethods,
};
use crate::script::dom::bindings::error::Fallible;
use crate::script::dom::bindings::inheritance::Castable;
use crate::script::dom::bindings::root::{Dom, DomRoot};
use crate::script::dom::bindings::str::DOMString;
use crate::script::dom::event::Event;
use crate::script::dom::mediastreamtrack::MediaStreamTrack;
use crate::script::dom::window::Window;
use crate::script_bindings::reflector::reflect_dom_object_with_proto;

#[dom_struct]
pub(crate) struct RTCTrackEvent {
    event: Event,
    track: Dom<MediaStreamTrack>,
}

impl RTCTrackEvent {
    fn new_inherited(track: &MediaStreamTrack) -> RTCTrackEvent {
        RTCTrackEvent {
            event: Event::new_inherited(),
            track: Dom::from_ref(track),
        }
    }

    pub(crate) fn new(
        cx: &mut js::context::JSContext,
        window: &Window,
        type_: Atom,
        bubbles: bool,
        cancelable: bool,
        track: &MediaStreamTrack,
    ) -> DomRoot<RTCTrackEvent> {
        Self::new_with_proto(cx, window, None, type_, bubbles, cancelable, track)
    }

    fn new_with_proto(
        cx: &mut js::context::JSContext,
        window: &Window,
        proto: Option<HandleObject>,
        type_: Atom,
        bubbles: bool,
        cancelable: bool,
        track: &MediaStreamTrack,
    ) -> DomRoot<RTCTrackEvent> {
        let trackevent = reflect_dom_object_with_proto(
            cx,
            Box::new(RTCTrackEvent::new_inherited(track)),
            window,
            proto,
        );
        {
            let event = trackevent.upcast::<Event>();
            event.init_event(type_, bubbles, cancelable);
        }
        trackevent
    }
}

impl RTCTrackEventMethods<crate::script::DomTypeHolder> for RTCTrackEvent {
    /// <https://w3c.github.io/webrtc-pc/#dom-rtctrackevent-constructor>
    fn Constructor(
        cx: &mut js::context::JSContext,
        window: &Window,
        proto: Option<HandleObject>,
        type_: DOMString,
        init: &RTCTrackEventBinding::RTCTrackEventInit,
    ) -> Fallible<DomRoot<RTCTrackEvent>> {
        Ok(RTCTrackEvent::new_with_proto(
            cx,
            window,
            proto,
            Atom::from(type_),
            init.parent.bubbles,
            init.parent.cancelable,
            &init.track,
        ))
    }

    /// <https://w3c.github.io/webrtc-pc/#dom-rtctrackevent-track>
    fn Track(&self) -> DomRoot<MediaStreamTrack> {
        DomRoot::from_ref(&*self.track)
    }

    /// <https://dom.spec.whatwg.org/#dom-event-istrusted>
    fn IsTrusted(&self) -> bool {
        self.event.IsTrusted()
    }
}
