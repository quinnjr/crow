/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use euclid::Size2D;
use js::context::JSContext;
use satellite_macros::dom_struct;
use style_traits::CSSPixel;

use crate::script::dom::bindings::codegen::Bindings::PaintSizeBinding::PaintSizeMethods;
use crate::script::dom::bindings::num::Finite;
use crate::script::dom::bindings::root::DomRoot;
use crate::script::dom::paintworkletglobalscope::PaintWorkletGlobalScope;
use crate::script_bindings::reflector::{Reflector, reflect_dom_object};

#[dom_struct]
pub(crate) struct PaintSize {
    reflector: Reflector,
    width: Finite<f64>,
    height: Finite<f64>,
}

impl PaintSize {
    fn new_inherited(size: Size2D<f32, CSSPixel>) -> PaintSize {
        PaintSize {
            reflector: Reflector::new(),
            width: Finite::wrap(size.width as f64),
            height: Finite::wrap(size.height as f64),
        }
    }

    pub(crate) fn new(
        cx: &mut JSContext,
        global: &PaintWorkletGlobalScope,
        size: Size2D<f32, CSSPixel>,
    ) -> DomRoot<PaintSize> {
        reflect_dom_object(cx, Box::new(PaintSize::new_inherited(size)), global)
    }
}

impl PaintSizeMethods<crate::script::DomTypeHolder> for PaintSize {
    /// <https://drafts.css-houdini.org/css-paint-api/#paintsize>
    fn Width(&self) -> Finite<f64> {
        self.width
    }

    /// <https://drafts.css-houdini.org/css-paint-api/#paintsize>
    fn Height(&self) -> Finite<f64> {
        self.height
    }
}
