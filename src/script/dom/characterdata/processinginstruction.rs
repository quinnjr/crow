/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use satellite_macros::dom_struct;

use crate::script::dom::bindings::codegen::Bindings::ProcessingInstructionBinding::ProcessingInstructionMethods;
use crate::script::dom::bindings::root::DomRoot;
use crate::script::dom::bindings::str::DOMString;
use crate::script::dom::characterdata::CharacterData;
use crate::script::dom::document::Document;
use crate::script::dom::node::Node;
use crate::script_bindings::domstring::TracedDOMString;

/// An HTML processing instruction node.
#[dom_struct]
pub(crate) struct ProcessingInstruction {
    characterdata: CharacterData,
    target: TracedDOMString,
}

impl ProcessingInstruction {
    fn new_inherited(
        target: DOMString,
        data: DOMString,
        document: &Document,
    ) -> ProcessingInstruction {
        ProcessingInstruction {
            characterdata: CharacterData::new_inherited(data, document),
            target: target.traced(),
        }
    }

    pub(crate) fn new(
        cx: &mut js::context::JSContext,
        target: DOMString,
        data: DOMString,
        document: &Document,
    ) -> DomRoot<ProcessingInstruction> {
        Node::reflect_node(
            cx,
            Box::new(ProcessingInstruction::new_inherited(target, data, document)),
            document,
        )
    }
}

impl ProcessingInstruction {
    pub(crate) fn target(&self) -> &TracedDOMString {
        &self.target
    }
}

impl ProcessingInstructionMethods<crate::script::DomTypeHolder> for ProcessingInstruction {
    /// <https://dom.spec.whatwg.org/#dom-processinginstruction-target>
    fn Target(&self) -> DOMString {
        self.target.clone().root()
    }
}
