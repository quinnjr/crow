/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use js::context::JSContext;
use satellite_macros::dom_struct;

use crate::script::dom::bindings::codegen::Bindings::PerformanceNavigationBinding::{
    PerformanceNavigationConstants, PerformanceNavigationMethods,
};
use crate::script::dom::bindings::codegen::Bindings::WindowBinding::Window_Binding::WindowMethods;
use crate::script::dom::bindings::reflector::DomGlobal;
use crate::script::dom::bindings::root::DomRoot;
use crate::script::dom::globalscope::GlobalScope;
use crate::script_bindings::reflector::{Reflector, reflect_dom_object};

#[dom_struct]
pub(crate) struct PerformanceNavigation {
    reflector_: Reflector,
}

impl PerformanceNavigation {
    fn new_inherited() -> PerformanceNavigation {
        PerformanceNavigation {
            reflector_: Reflector::new(),
        }
    }

    pub(crate) fn new(cx: &mut JSContext, global: &GlobalScope) -> DomRoot<PerformanceNavigation> {
        reflect_dom_object(cx, Box::new(PerformanceNavigation::new_inherited()), global)
    }
}

impl PerformanceNavigationMethods<crate::script::DomTypeHolder> for PerformanceNavigation {
    /// <https://w3c.github.io/navigation-timing/#dom-performancenavigation-type>
    fn Type(&self) -> u16 {
        PerformanceNavigationConstants::TYPE_NAVIGATE
    }

    /// <https://w3c.github.io/navigation-timing/#dom-performancenavigation-redirectcount>
    fn RedirectCount(&self) -> u16 {
        self.global().as_window().Document().get_redirect_count()
    }
}
