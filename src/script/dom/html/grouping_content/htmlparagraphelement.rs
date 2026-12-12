/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::rc::Rc;

use html5ever::{LocalName, Prefix};
use js::rust::HandleObject;
use satellite_macros::dom_struct;

use crate::script::dom::bindings::codegen::Bindings::HTMLParagraphElementBinding::HTMLParagraphElementMethods;
use crate::script::dom::bindings::root::DomRoot;
use crate::script::dom::bindings::str::DOMString;
use crate::script::dom::document::Document;
use crate::script::dom::html::htmlelement::HTMLElement;
use crate::script::dom::node::Node;

#[dom_struct]
pub(crate) struct HTMLParagraphElement {
    htmlelement: HTMLElement,
}

impl HTMLParagraphElement {
    fn new_inherited(
        local_name: LocalName,
        prefix: Option<Prefix>,
        document: &Document,
    ) -> HTMLParagraphElement {
        HTMLParagraphElement {
            htmlelement: HTMLElement::new_inherited(local_name, prefix, document),
        }
    }

    pub(crate) fn new(
        cx: &mut js::context::JSContext,
        local_name: LocalName,
        prefix: Option<Prefix>,
        document: &Document,
        proto: Option<HandleObject>,
    ) -> DomRoot<HTMLParagraphElement> {
        Node::reflect_weak_referenceable_node_with_proto(
            cx,
            Rc::new(HTMLParagraphElement::new_inherited(
                local_name, prefix, document,
            )),
            document,
            proto,
        )
    }
}

impl HTMLParagraphElementMethods<crate::script::DomTypeHolder> for HTMLParagraphElement {
    // https://html.spec.whatwg.org/multipage/#dom-p-align
    make_getter!(Align, "align");

    // https://html.spec.whatwg.org/multipage/#dom-p-align
    make_setter!(SetAlign, "align");
}
