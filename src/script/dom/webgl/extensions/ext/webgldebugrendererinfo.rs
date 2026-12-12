/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use js::context::JSContext;
use satellite_macros::dom_struct;

use super::{WebGLExtension, WebGLExtensionSpec, WebGLExtensions};
use crate::script::dom::bindings::codegen::Bindings::WEBGLDebugRendererInfoBinding::WEBGLDebugRendererInfoConstants;
use crate::script::dom::bindings::reflector::DomGlobal;
use crate::script::dom::bindings::root::DomRoot;
use crate::script::dom::webgl::webglrenderingcontext::WebGLRenderingContext;
use crate::script_bindings::reflector::{Reflector, reflect_dom_object};

#[dom_struct]
pub(crate) struct WEBGLDebugRendererInfo {
    reflector_: Reflector,
}

impl WEBGLDebugRendererInfo {
    fn new_inherited() -> WEBGLDebugRendererInfo {
        Self {
            reflector_: Reflector::new(),
        }
    }
}

impl WebGLExtension for WEBGLDebugRendererInfo {
    type Extension = WEBGLDebugRendererInfo;
    fn new(cx: &mut JSContext, ctx: &WebGLRenderingContext) -> DomRoot<WEBGLDebugRendererInfo> {
        reflect_dom_object(cx, Box::new(Self::new_inherited()), &*ctx.global())
    }

    fn spec() -> WebGLExtensionSpec {
        WebGLExtensionSpec::All
    }

    fn is_supported(_ext: &WebGLExtensions) -> bool {
        true
    }

    fn enable(ext: &WebGLExtensions) {
        ext.enable_get_parameter_name(WEBGLDebugRendererInfoConstants::UNMASKED_VENDOR_WEBGL);
        ext.enable_get_parameter_name(WEBGLDebugRendererInfoConstants::UNMASKED_RENDERER_WEBGL);
    }

    fn name() -> &'static str {
        "WEBGL_debug_renderer_info"
    }
}
