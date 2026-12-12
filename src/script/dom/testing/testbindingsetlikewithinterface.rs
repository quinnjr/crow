/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

// check-tidy: no specs after this line

use indexmap::IndexSet;
use js::context::JSContext;
use js::rust::HandleObject;
use satellite_macros::dom_struct;

use crate::script::dom::bindings::codegen::Bindings::TestBindingSetlikeWithInterfaceBinding::TestBindingSetlikeWithInterfaceMethods;
use crate::script::dom::bindings::error::Fallible;
use crate::script::dom::bindings::root::DomRoot;
use crate::script::dom::globalscope::GlobalScope;
use crate::script::dom::testbinding::TestBinding;
use crate::script::setlike;
use crate::script_bindings::cell::DomRefCell;
use crate::script_bindings::like::Setlike;
use crate::script_bindings::reflector::{Reflector, reflect_dom_object_with_proto};

// setlike<TestBinding>
#[dom_struct]
pub(crate) struct TestBindingSetlikeWithInterface {
    reflector: Reflector,
    #[custom_trace]
    internal: DomRefCell<IndexSet<DomRoot<TestBinding>>>,
}

impl TestBindingSetlikeWithInterface {
    fn new(
        cx: &mut JSContext,
        global: &GlobalScope,
        proto: Option<HandleObject>,
    ) -> DomRoot<TestBindingSetlikeWithInterface> {
        reflect_dom_object_with_proto(
            cx,
            Box::new(TestBindingSetlikeWithInterface {
                reflector: Reflector::new(),
                internal: DomRefCell::new(IndexSet::new()),
            }),
            global,
            proto,
        )
    }
}

impl TestBindingSetlikeWithInterfaceMethods<crate::script::DomTypeHolder>
    for TestBindingSetlikeWithInterface
{
    fn Constructor(
        cx: &mut JSContext,
        global: &GlobalScope,
        proto: Option<HandleObject>,
    ) -> Fallible<DomRoot<TestBindingSetlikeWithInterface>> {
        Ok(TestBindingSetlikeWithInterface::new(cx, global, proto))
    }

    fn Size(&self) -> u32 {
        self.internal.borrow().len() as u32
    }
}

impl Setlike for TestBindingSetlikeWithInterface {
    type Key = DomRoot<TestBinding>;

    setlike!(self, internal);
}
