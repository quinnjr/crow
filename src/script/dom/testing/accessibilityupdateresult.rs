/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */
use js::context::JSContext;
use satellite_macros::dom_struct;

use crate::script::dom::bindings::codegen::Bindings::ServoTestUtilsBinding::AccessibilityUpdateResultMethods;
use crate::script::dom::bindings::root::DomRoot;
use crate::script::dom::globalscope::GlobalScope;
use crate::script_bindings::reflector::{Reflector, reflect_dom_object};

#[dom_struct]
pub(crate) struct AccessibilityUpdateResult {
    reflector_: Reflector,
    nodes_updated_from_dom: u32,
    nodes_updated_from_tree: u32,
    nodes_updated_bounds: u32,
    nodes_in_tree_update: u32,
}

impl AccessibilityUpdateResult {
    pub(crate) fn new_inherited(
        nodes_updated_from_dom: u32,
        nodes_updated_from_tree: u32,
        nodes_updated_bounds: u32,
        nodes_in_tree_update: u32,
    ) -> Self {
        Self {
            reflector_: Reflector::new(),
            nodes_updated_from_dom,
            nodes_updated_from_tree,
            nodes_updated_bounds,
            nodes_in_tree_update,
        }
    }

    pub(crate) fn new(
        cx: &mut JSContext,
        global: &GlobalScope,
        nodes_updated_from_dom: u32,
        nodes_updated_from_tree: u32,
        nodes_updated_bounds: u32,
        nodes_in_tree_update: u32,
    ) -> DomRoot<Self> {
        reflect_dom_object(
            cx,
            Box::new(Self::new_inherited(
                nodes_updated_from_dom,
                nodes_updated_from_tree,
                nodes_updated_bounds,
                nodes_in_tree_update,
            )),
            global,
        )
    }
}

impl AccessibilityUpdateResultMethods<crate::script::DomTypeHolder> for AccessibilityUpdateResult {
    fn NodesUpdatedFromDom(&self) -> u32 {
        self.nodes_updated_from_dom
    }

    fn NodesUpdatedFromTree(&self) -> u32 {
        self.nodes_updated_from_tree
    }

    fn NodesUpdatedBounds(&self) -> u32 {
        self.nodes_updated_bounds
    }

    fn NodesInTreeUpdate(&self) -> u32 {
        self.nodes_in_tree_update
    }
}
