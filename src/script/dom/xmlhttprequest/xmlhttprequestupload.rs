/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use js::context::JSContext;
use satellite_macros::dom_struct;

use crate::script::dom::bindings::root::DomRoot;
use crate::script::dom::globalscope::GlobalScope;
use crate::script::dom::xmlhttprequesteventtarget::XMLHttpRequestEventTarget;
use crate::script_bindings::reflector::reflect_dom_object;

#[dom_struct]
pub(crate) struct XMLHttpRequestUpload {
    eventtarget: XMLHttpRequestEventTarget,
}

impl XMLHttpRequestUpload {
    fn new_inherited() -> XMLHttpRequestUpload {
        XMLHttpRequestUpload {
            eventtarget: XMLHttpRequestEventTarget::new_inherited(),
        }
    }
    pub(crate) fn new(cx: &mut JSContext, global: &GlobalScope) -> DomRoot<XMLHttpRequestUpload> {
        reflect_dom_object(cx, Box::new(XMLHttpRequestUpload::new_inherited()), global)
    }
}
