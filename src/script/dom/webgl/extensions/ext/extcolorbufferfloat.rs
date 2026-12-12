/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use js::context::JSContext;
use satellite_macros::dom_struct;

use super::{WebGLExtension, WebGLExtensionSpec, WebGLExtensions};
use crate::canvas_traits::webgl::WebGLVersion;
use crate::script::dom::bindings::codegen::Bindings::WebGL2RenderingContextBinding::WebGL2RenderingContextConstants as constants;
use crate::script::dom::bindings::reflector::DomGlobal;
use crate::script::dom::bindings::root::DomRoot;
use crate::script::dom::webgl::webglrenderingcontext::WebGLRenderingContext;
use crate::script_bindings::reflector::{Reflector, reflect_dom_object};

/// Float internal formats this extension makes color-renderable.
pub(crate) const COLOR_RENDERABLE_FORMATS: &[u32] = &[
    constants::R16F,
    constants::RG16F,
    constants::RGBA16F,
    constants::R32F,
    constants::RG32F,
    constants::RGBA32F,
    constants::R11F_G11F_B10F,
];

#[dom_struct]
pub(crate) struct EXTColorBufferFloat {
    reflector_: Reflector,
}

impl EXTColorBufferFloat {
    fn new_inherited() -> EXTColorBufferFloat {
        Self {
            reflector_: Reflector::new(),
        }
    }
}

impl WebGLExtension for EXTColorBufferFloat {
    type Extension = EXTColorBufferFloat;
    fn new(cx: &mut JSContext, ctx: &WebGLRenderingContext) -> DomRoot<EXTColorBufferFloat> {
        reflect_dom_object(cx, Box::new(Self::new_inherited()), &*ctx.global())
    }

    fn spec() -> WebGLExtensionSpec {
        WebGLExtensionSpec::Specific(WebGLVersion::WebGL2)
    }

    fn is_supported(ext: &WebGLExtensions) -> bool {
        // Core in desktop GL 3.0; GLES needs the extension.
        !ext.is_gles() || ext.supports_gl_extension("GL_EXT_color_buffer_float")
    }

    fn enable(_ext: &WebGLExtensions) {}

    fn name() -> &'static str {
        "EXT_color_buffer_float"
    }
}
