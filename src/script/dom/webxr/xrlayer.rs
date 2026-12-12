/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use js::context::JSContext;
use satellite_macros::dom_struct;

use crate::canvas_traits::webgl::WebGLContextId;
use crate::script::canvas_context::CanvasContext as _;
use crate::script::dom::bindings::inheritance::Castable;
use crate::script::dom::bindings::root::Dom;
use crate::script::dom::eventtarget::EventTarget;
use crate::script::dom::webgl::webglrenderingcontext::WebGLRenderingContext;
use crate::script::dom::xrframe::XRFrame;
use crate::script::dom::xrsession::XRSession;
use crate::script::dom::xrwebgllayer::XRWebGLLayer;
use crate::webxr_api::LayerId;

#[dom_struct]
pub(crate) struct XRLayer {
    event_target: EventTarget,
    session: Dom<XRSession>,
    context: Dom<WebGLRenderingContext>,
    /// If none, the session is inline (the composition disabled flag is true)
    /// and this is a XRWebGLLayer.
    #[no_trace]
    layer_id: Option<LayerId>,
}

impl XRLayer {
    pub(crate) fn new_inherited(
        session: &XRSession,
        context: &WebGLRenderingContext,
        layer_id: Option<LayerId>,
    ) -> XRLayer {
        XRLayer {
            event_target: EventTarget::new_inherited(),
            session: Dom::from_ref(session),
            context: Dom::from_ref(context),
            layer_id,
        }
    }

    pub(crate) fn layer_id(&self) -> Option<LayerId> {
        self.layer_id
    }

    pub(crate) fn context_id(&self) -> WebGLContextId {
        self.context.context_id()
    }

    pub(crate) fn context(&self) -> &WebGLRenderingContext {
        &self.context
    }

    pub(crate) fn session(&self) -> &XRSession {
        &self.session
    }

    pub(crate) fn begin_frame(&self, cx: &mut JSContext, frame: &XRFrame) -> Option<()> {
        // TODO: Implement this for other layer types
        if let Some(this) = self.downcast::<XRWebGLLayer>() {
            this.begin_frame(cx, frame)
        } else {
            unimplemented!()
        }
    }

    pub(crate) fn end_frame(&self, frame: &XRFrame) -> Option<()> {
        // TODO: Implement this for other layer types
        if let Some(this) = self.downcast::<XRWebGLLayer>() {
            this.end_frame(frame)
        } else {
            unimplemented!()
        }
    }
}
