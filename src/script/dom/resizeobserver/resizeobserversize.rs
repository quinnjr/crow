/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use js::context::JSContext;
use satellite_macros::dom_struct;

use crate::script::dom::bindings::codegen::Bindings::ResizeObserverSizeBinding::ResizeObserverSizeMethods;
use crate::script::dom::bindings::root::DomRoot;
use crate::script::dom::window::Window;
use crate::script_bindings::reflector::{Reflector, reflect_dom_object_with_proto};

/// Non-DOM implementation backing `ResizeObserverSize`.
#[derive(Clone, Copy, JSTraceable, MallocSizeOf, PartialEq)]
pub(crate) struct ResizeObserverSizeImpl {
    pub inline_size: f64,
    pub block_size: f64,
}

/// <https://drafts.csswg.org/resize-observer/#resizeobserversize>
#[dom_struct]
pub(crate) struct ResizeObserverSize {
    reflector_: Reflector,
    size_impl: ResizeObserverSizeImpl,
}

impl ResizeObserverSize {
    fn new_inherited(size_impl: ResizeObserverSizeImpl) -> ResizeObserverSize {
        ResizeObserverSize {
            reflector_: Reflector::new(),
            size_impl,
        }
    }

    pub(crate) fn new(
        cx: &mut JSContext,
        window: &Window,
        size_impl: ResizeObserverSizeImpl,
    ) -> DomRoot<ResizeObserverSize> {
        let observer_size = Box::new(ResizeObserverSize::new_inherited(size_impl));
        reflect_dom_object_with_proto(cx, observer_size, window, None)
    }
}

impl ResizeObserverSizeMethods<crate::script::DomTypeHolder> for ResizeObserverSize {
    /// <https://drafts.csswg.org/resize-observer/#dom-resizeobserversize-inlinesize>
    fn InlineSize(&self) -> f64 {
        self.size_impl.inline_size
    }

    /// <https://drafts.csswg.org/resize-observer/#dom-resizeobserversize-blocksize>
    fn BlockSize(&self) -> f64 {
        self.size_impl.block_size
    }
}
