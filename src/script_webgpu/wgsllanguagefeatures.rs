/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

// check-tidy: no specs after this line

use std::marker::PhantomData;

use indexmap::IndexSet;
use js::context::JSContext;
use js::gc::HandleObject;
use satellite_macros::{JSTraceable, MallocSizeOf, dom_struct};

use crate::script_bindings::DomTypes;
use crate::script_bindings::cell::DomRefCell;
use crate::script_bindings::codegen::GenericBindings::WebGPUBinding::{
    WGSLLanguageFeaturesMethods, WGSLLanguageFeaturesWrap,
};
use crate::script_bindings::domstring::TracedDOMString;
use crate::script_bindings::like::Setlike;
use crate::script_bindings::reflector::{Reflector, reflect_dom_object_with_proto_and_wrap};
use crate::script_webgpu::dom::bindings::root::DomRoot;
use crate::script_webgpu::dom::bindings::str::DOMString;
use crate::script_webgpu::traits::Equivalence;
use crate::webgpu_traits::ImplementedLanguageExtension;

#[dom_struct]
pub struct WGSLLanguageFeatures<D: DomTypes> {
    reflector: Reflector,
    // internal storage for features
    #[custom_trace]
    internal: DomRefCell<IndexSet<TracedDOMString>>,
    #[no_trace = "PhantomData does not exist"]
    phantom: PhantomData<D>,
}

impl<D: Equivalence> WGSLLanguageFeatures<D> {
    pub fn new(
        cx: &mut JSContext,
        global: &D::GlobalScope,
        proto: Option<HandleObject>,
    ) -> DomRoot<Self> {
        reflect_dom_object_with_proto_and_wrap::<D, _, _>(
            cx,
            Box::new(Self {
                reflector: Reflector::new(),
                internal: DomRefCell::new(
                    ImplementedLanguageExtension::all()
                        .iter()
                        // we filter out this until we implement it in servo
                        .filter(|ext| {
                            !matches!(ext, ImplementedLanguageExtension::ImmediateAddressSpace)
                        })
                        .map(|le| DOMString::from_static(le.to_ident()).traced())
                        .collect(),
                ),
                phantom: PhantomData,
            }),
            global,
            proto,
            WGSLLanguageFeaturesWrap::<D>,
        )
    }
}

impl<D: DomTypes> WGSLLanguageFeaturesMethods<D> for WGSLLanguageFeatures<D> {
    fn Size(&self) -> u32 {
        self.internal.borrow().len() as u32
    }
}

impl<D: DomTypes> Setlike for WGSLLanguageFeatures<D> {
    type Key = DOMString;

    #[inline(always)]
    fn get_index(&self, cx: &mut JSContext, index: u32) -> Option<Self::Key> {
        self.internal
            .get_index(cx, index)
            .map(|domstring| domstring.root())
    }
    #[inline(always)]
    fn size(&self, cx: &mut JSContext) -> u32 {
        self.internal.size(cx)
    }
    #[inline(always)]
    fn add(&self, _cx: &mut JSContext, _key: Self::Key) {
        unreachable!("readonly");
    }
    #[inline(always)]
    fn has(&self, cx: &mut JSContext, key: Self::Key) -> bool {
        self.internal.has(cx, key.traced())
    }
    #[inline(always)]
    fn clear(&self, _cx: &mut JSContext) {
        unreachable!("readonly");
    }
    #[inline(always)]
    fn delete(&self, _cx: &mut JSContext, _key: Self::Key) -> bool {
        unreachable!("readonly");
    }
}
