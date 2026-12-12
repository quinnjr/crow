/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use js::context::JSContext;
use satellite_macros::dom_struct;

use crate::script::dom::bindings::codegen::Bindings::XRHitTestResultBinding::XRHitTestResultMethods;
use crate::script::dom::bindings::reflector::DomGlobal;
use crate::script::dom::bindings::root::{Dom, DomRoot};
use crate::script::dom::window::Window;
use crate::script::dom::xrframe::XRFrame;
use crate::script::dom::xrpose::XRPose;
use crate::script::dom::xrspace::XRSpace;
use crate::script_bindings::reflector::{Reflector, reflect_dom_object};
use crate::webxr_api::HitTestResult;

#[dom_struct]
pub(crate) struct XRHitTestResult {
    reflector_: Reflector,
    #[no_trace]
    result: HitTestResult,
    frame: Dom<XRFrame>,
}

impl XRHitTestResult {
    fn new_inherited(result: HitTestResult, frame: &XRFrame) -> XRHitTestResult {
        XRHitTestResult {
            reflector_: Reflector::new(),
            result,
            frame: Dom::from_ref(frame),
        }
    }

    pub(crate) fn new(
        cx: &mut JSContext,
        window: &Window,
        result: HitTestResult,
        frame: &XRFrame,
    ) -> DomRoot<XRHitTestResult> {
        reflect_dom_object(
            cx,
            Box::new(XRHitTestResult::new_inherited(result, frame)),
            window,
        )
    }
}

impl XRHitTestResultMethods<crate::script::DomTypeHolder> for XRHitTestResult {
    /// <https://immersive-web.github.io/hit-test/#dom-xrhittestresult-getpose>
    fn GetPose(&self, cx: &mut JSContext, base: &XRSpace) -> Option<DomRoot<XRPose>> {
        let base = self.frame.get_pose(base)?;
        let pose = self.result.space.then(&base.inverse());
        Some(XRPose::new(cx, self.global().as_window(), pose.cast_unit()))
    }
}
