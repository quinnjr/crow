/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */
use js::context::JSContext;
use js::gc::MutableHandleValue;
use satellite_macros::dom_struct;

use crate::script::dom::bindings::codegen::Bindings::ServoTestUtilsBinding::LayoutResultMethods;
use crate::script::dom::bindings::root::DomRoot;
use crate::script::dom::bindings::utils::to_frozen_array;
use crate::script::dom::globalscope::GlobalScope;
use crate::script_bindings::domstring::{DOMString, TracedDOMString};
use crate::script_bindings::reflector::{Reflector, reflect_dom_object};

#[dom_struct]
pub(crate) struct LayoutResult {
    reflector_: Reflector,
    phases: Vec<TracedDOMString>,
    rebuilt_fragment_count: u32,
    restyle_fragment_count: u32,
    only_descendants_changed_count: u32,
}

impl LayoutResult {
    pub(crate) fn new_inherited(
        phases: Vec<DOMString>,
        rebuilt_fragment_count: u32,
        restyle_fragment_count: u32,
        only_descendants_changed_count: u32,
    ) -> Self {
        Self {
            reflector_: Reflector::new(),
            phases: phases
                .into_iter()
                .map(|domstring| domstring.traced())
                .collect(),
            rebuilt_fragment_count,
            restyle_fragment_count,
            only_descendants_changed_count,
        }
    }

    pub(crate) fn new(
        cx: &mut JSContext,
        global: &GlobalScope,
        phases: Vec<DOMString>,
        rebuilt_fragment_count: u32,
        restyle_fragment_count: u32,
        only_descendants_changed_count: u32,
    ) -> DomRoot<Self> {
        reflect_dom_object(
            cx,
            Box::new(Self::new_inherited(
                phases,
                rebuilt_fragment_count,
                restyle_fragment_count,
                only_descendants_changed_count,
            )),
            global,
        )
    }
}

impl LayoutResultMethods<crate::script::DomTypeHolder> for LayoutResult {
    fn Phases(&self, cx: &mut JSContext, return_value: MutableHandleValue) {
        to_frozen_array(cx, &self.phases, return_value);
    }

    fn RebuiltFragmentCount(&self) -> u32 {
        self.rebuilt_fragment_count
    }

    fn RestyleFragmentCount(&self) -> u32 {
        self.restyle_fragment_count
    }

    fn OnlyDescendantsChangedCount(&self) -> u32 {
        self.only_descendants_changed_count
    }
}
