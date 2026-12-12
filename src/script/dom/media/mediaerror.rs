/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use js::context::JSContext;
use satellite_macros::dom_struct;

use crate::script::dom::bindings::codegen::Bindings::MediaErrorBinding::MediaErrorMethods;
use crate::script::dom::bindings::root::DomRoot;
use crate::script::dom::bindings::str::DOMString;
use crate::script::dom::window::Window;
use crate::script_bindings::reflector::{Reflector, reflect_dom_object};

#[dom_struct]
pub(crate) struct MediaError {
    reflector_: Reflector,
    code: u16,
}

impl MediaError {
    fn new_inherited(code: u16) -> MediaError {
        MediaError {
            reflector_: Reflector::new(),
            code,
        }
    }

    pub(crate) fn new(cx: &mut JSContext, window: &Window, code: u16) -> DomRoot<MediaError> {
        reflect_dom_object(cx, Box::new(MediaError::new_inherited(code)), window)
    }
}

impl MediaErrorMethods<crate::script::DomTypeHolder> for MediaError {
    /// <https://html.spec.whatwg.org/multipage/#dom-mediaerror-code>
    fn Code(&self) -> u16 {
        self.code
    }

    /// <https://html.spec.whatwg.org/multipage/#dom-mediaerror-message>
    fn Message(&self) -> DOMString {
        DOMString::new()
    }
}
