/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use js::context::JSContext;
use satellite_macros::dom_struct;

use crate::script::dom::bindings::codegen::Bindings::XRJointPoseBinding::XRJointPoseMethods;
use crate::script::dom::bindings::num::Finite;
use crate::script::dom::bindings::root::DomRoot;
use crate::script::dom::window::Window;
use crate::script::dom::xrpose::XRPose;
use crate::script::dom::xrrigidtransform::XRRigidTransform;
use crate::script::dom::xrsession::ApiRigidTransform;
use crate::script_bindings::reflector::reflect_dom_object;

#[dom_struct]
pub(crate) struct XRJointPose {
    pose: XRPose,
    radius: Option<f32>,
}

impl XRJointPose {
    fn new_inherited(transform: &XRRigidTransform, radius: Option<f32>) -> XRJointPose {
        XRJointPose {
            pose: XRPose::new_inherited(transform),
            radius,
        }
    }

    pub(crate) fn new(
        cx: &mut JSContext,
        window: &Window,
        pose: ApiRigidTransform,
        radius: Option<f32>,
    ) -> DomRoot<XRJointPose> {
        let transform = XRRigidTransform::new(cx, window, pose);
        reflect_dom_object(
            cx,
            Box::new(XRJointPose::new_inherited(&transform, radius)),
            window,
        )
    }
}

impl XRJointPoseMethods<crate::script::DomTypeHolder> for XRJointPose {
    /// <https://immersive-web.github.io/webxr/#dom-XRJointPose-views>
    fn GetRadius(&self) -> Option<Finite<f32>> {
        self.radius.map(Finite::wrap)
    }
}
