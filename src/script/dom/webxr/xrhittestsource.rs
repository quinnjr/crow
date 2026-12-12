/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use js::context::JSContext;
use satellite_macros::dom_struct;

use crate::script::dom::bindings::codegen::Bindings::XRHitTestSourceBinding::XRHitTestSourceMethods;
use crate::script::dom::bindings::root::{Dom, DomRoot};
use crate::script::dom::window::Window;
use crate::script::dom::xrsession::XRSession;
use crate::script_bindings::reflector::{Reflector, reflect_dom_object};
use crate::webxr_api::HitTestId;

#[dom_struct]
pub(crate) struct XRHitTestSource {
    reflector_: Reflector,
    #[no_trace]
    id: HitTestId,
    session: Dom<XRSession>,
}

impl XRHitTestSource {
    fn new_inherited(id: HitTestId, session: &XRSession) -> XRHitTestSource {
        XRHitTestSource {
            reflector_: Reflector::new(),
            id,
            session: Dom::from_ref(session),
        }
    }

    pub(crate) fn new(
        cx: &mut JSContext,
        window: &Window,
        id: HitTestId,
        session: &XRSession,
    ) -> DomRoot<XRHitTestSource> {
        reflect_dom_object(
            cx,
            Box::new(XRHitTestSource::new_inherited(id, session)),
            window,
        )
    }

    pub(crate) fn id(&self) -> HitTestId {
        self.id
    }
}

impl XRHitTestSourceMethods<crate::script::DomTypeHolder> for XRHitTestSource {
    /// <https://immersive-web.github.io/hit-test/#dom-xrhittestsource-cancel>
    fn Cancel(&self) {
        self.session.with_session(|s| s.cancel_hit_test(self.id));
    }
}
