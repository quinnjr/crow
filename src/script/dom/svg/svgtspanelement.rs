/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::rc::Rc;

use html5ever::{LocalName, Prefix};
use js::rust::HandleObject;
use satellite_macros::dom_struct;

use crate::script::dom::bindings::inheritance::Castable;
use crate::script::dom::bindings::root::DomRoot;
use crate::script::dom::document::Document;
use crate::script::dom::node::Node;
use crate::script::dom::node::virtualmethods::VirtualMethods;
use crate::script::dom::svg::svgtextpositioningelement::SVGTextPositioningElement;

#[dom_struct]
pub(crate) struct SVGTSpanElement {
    svgtextpositioningelement: SVGTextPositioningElement,
}

impl SVGTSpanElement {
    fn new_inherited(
        local_name: LocalName,
        prefix: Option<Prefix>,
        document: &Document,
    ) -> SVGTSpanElement {
        SVGTSpanElement {
            svgtextpositioningelement: SVGTextPositioningElement::new_inherited(
                local_name, prefix, document,
            ),
        }
    }

    pub(crate) fn new(
        cx: &mut js::context::JSContext,
        local_name: LocalName,
        prefix: Option<Prefix>,
        document: &Document,
        proto: Option<HandleObject>,
    ) -> DomRoot<SVGTSpanElement> {
        Node::reflect_weak_referenceable_node_with_proto(
            cx,
            Rc::new(SVGTSpanElement::new_inherited(local_name, prefix, document)),
            document,
            proto,
        )
    }
}

impl VirtualMethods for SVGTSpanElement {
    fn super_type(&self) -> Option<&dyn VirtualMethods> {
        Some(self.upcast::<SVGTextPositioningElement>() as &dyn VirtualMethods)
    }
}
