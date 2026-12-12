/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use js::rust::HandleObject;
use satellite_macros::dom_struct;

use crate::script::dom::bindings::codegen::Bindings::CommentBinding::CommentMethods;
use crate::script::dom::bindings::codegen::Bindings::WindowBinding::WindowMethods;
use crate::script::dom::bindings::error::Fallible;
use crate::script::dom::bindings::root::DomRoot;
use crate::script::dom::bindings::str::DOMString;
use crate::script::dom::characterdata::CharacterData;
use crate::script::dom::document::Document;
use crate::script::dom::node::Node;
use crate::script::dom::window::Window;

/// An HTML comment.
#[dom_struct]
pub(crate) struct Comment {
    characterdata: CharacterData,
}

impl Comment {
    fn new_inherited(text: DOMString, document: &Document) -> Comment {
        Comment {
            characterdata: CharacterData::new_inherited(text, document),
        }
    }

    pub(crate) fn new(
        cx: &mut js::context::JSContext,
        text: DOMString,
        document: &Document,
        proto: Option<HandleObject>,
    ) -> DomRoot<Comment> {
        Node::reflect_node_with_proto(
            cx,
            Box::new(Comment::new_inherited(text, document)),
            document,
            proto,
        )
    }
}

impl CommentMethods<crate::script::DomTypeHolder> for Comment {
    /// <https://dom.spec.whatwg.org/#dom-comment-comment>
    fn Constructor(
        cx: &mut js::context::JSContext,
        window: &Window,
        proto: Option<HandleObject>,
        data: DOMString,
    ) -> Fallible<DomRoot<Comment>> {
        let document = window.Document();
        Ok(Comment::new(cx, data, &document, proto))
    }
}
