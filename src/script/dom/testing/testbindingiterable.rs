/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

// check-tidy: no specs after this line

use js::context::JSContext;
use js::rust::HandleObject;
use satellite_macros::dom_struct;

use crate::script::dom::bindings::codegen::Bindings::TestBindingIterableBinding::TestBindingIterableMethods;
use crate::script::dom::bindings::error::Fallible;
use crate::script::dom::bindings::root::DomRoot;
use crate::script::dom::bindings::str::DOMString;
use crate::script::dom::globalscope::GlobalScope;
use crate::script_bindings::cell::DomRefCell;
use crate::script_bindings::domstring::TracedDOMString;
use crate::script_bindings::reflector::{Reflector, reflect_dom_object_with_proto};

#[dom_struct]
pub(crate) struct TestBindingIterable {
    reflector: Reflector,
    vals: DomRefCell<Vec<TracedDOMString>>,
}

impl TestBindingIterable {
    fn new(
        cx: &mut JSContext,
        global: &GlobalScope,
        proto: Option<HandleObject>,
    ) -> DomRoot<TestBindingIterable> {
        reflect_dom_object_with_proto(
            cx,
            Box::new(TestBindingIterable {
                reflector: Reflector::new(),
                vals: DomRefCell::new(vec![]),
            }),
            global,
            proto,
        )
    }
}

impl TestBindingIterableMethods<crate::script::DomTypeHolder> for TestBindingIterable {
    fn Constructor(
        cx: &mut JSContext,
        global: &GlobalScope,
        proto: Option<HandleObject>,
    ) -> Fallible<DomRoot<TestBindingIterable>> {
        Ok(TestBindingIterable::new(cx, global, proto))
    }

    fn Add(&self, v: DOMString) {
        self.vals.borrow_mut().push(v.traced());
    }
    fn Length(&self) -> u32 {
        self.vals.borrow().len() as u32
    }
    fn GetItem(&self, n: u32) -> DOMString {
        self.IndexedGetter(n).unwrap_or_default()
    }
    fn IndexedGetter(&self, n: u32) -> Option<DOMString> {
        self.vals
            .borrow()
            .get(n as usize)
            .cloned()
            .map(|domstring| domstring.root())
    }
}
