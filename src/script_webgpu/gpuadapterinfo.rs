/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::marker::PhantomData;

use js::context::JSContext;
use satellite_macros::{JSTraceable, MallocSizeOf, dom_struct};

use crate::script_bindings::DomTypes;
use crate::script_bindings::codegen::GenericBindings::WebGPUBinding::{
    GPUAdapterInfoMethods, GPUAdapterInfoWrap,
};
use crate::script_bindings::domstring::TracedDOMString;
use crate::script_bindings::reflector::{
    DomGlobalGeneric, Reflector, reflect_dom_object_with_wrap,
};
use crate::script_webgpu::dom::bindings::root::DomRoot;
use crate::script_webgpu::dom::bindings::str::DOMString;
use crate::script_webgpu::traits::{Equivalence, WebGPUGlobalTrait};

#[dom_struct]
pub struct GPUAdapterInfo<D: DomTypes> {
    reflector_: Reflector,
    vendor: TracedDOMString,
    architecture: TracedDOMString,
    device: TracedDOMString,
    description: TracedDOMString,
    subgroup_min_size: u32,
    subgroup_max_size: u32,
    is_fallback_adapter: bool,
    #[no_trace = "Phantom data is not real"]
    phantom: PhantomData<D>,
}

impl<D: Equivalence> GPUAdapterInfo<D> {
    fn new_inherited(
        vendor: DOMString,
        architecture: DOMString,
        device: DOMString,
        description: DOMString,
        subgroup_min_size: u32,
        subgroup_max_size: u32,
        is_fallback_adapter: bool,
    ) -> Self {
        Self {
            reflector_: Reflector::new(),
            vendor: vendor.traced(),
            architecture: architecture.traced(),
            device: device.traced(),
            description: description.traced(),
            subgroup_min_size,
            subgroup_max_size,
            is_fallback_adapter,
            phantom: PhantomData,
        }
    }

    #[expect(clippy::too_many_arguments)]
    pub(crate) fn new(
        cx: &mut JSContext,
        global: &D::GlobalScope,
        vendor: DOMString,
        architecture: DOMString,
        device: DOMString,
        description: DOMString,
        subgroup_min_size: u32,
        subgroup_max_size: u32,
        is_fallback_adapter: bool,
    ) -> DomRoot<Self> {
        reflect_dom_object_with_wrap::<D, _, _>(
            cx,
            Box::new(Self::new_inherited(
                vendor,
                architecture,
                device,
                description,
                subgroup_min_size,
                subgroup_max_size,
                is_fallback_adapter,
            )),
            global,
            GPUAdapterInfoWrap::<D>,
        )
    }

    pub(crate) fn clone_from(
        cx: &mut JSContext,
        global: &D::GlobalScope,
        info: &GPUAdapterInfo<D>,
    ) -> DomRoot<Self> {
        Self::new(
            cx,
            global,
            info.vendor.clone().root(),
            info.architecture.clone().root(),
            info.device.clone().root(),
            info.description.clone().root(),
            info.subgroup_min_size,
            info.subgroup_max_size,
            info.is_fallback_adapter,
        )
    }
}

impl<D: Equivalence> GPUAdapterInfo<D> {
    /// The GPU's identity is a strong fingerprint, so canvas fingerprinting
    /// protection withholds it, as the spec allows by returning empty strings.
    /// WebGL's `WEBGL_debug_renderer_info` is masked likewise. This is checked
    /// on every read, so that turning protection on hides it from adapters
    /// that already exist.
    fn identity(&self, value: &TracedDOMString) -> DOMString {
        if self.is_protected() {
            DOMString::new()
        } else {
            value.clone().root()
        }
    }

    fn is_protected(&self) -> bool {
        !<Self as DomGlobalGeneric<D>>::global_from_reflector(self)
            .fingerprint_protection()
            .is_off()
    }
}

impl<D: Equivalence> GPUAdapterInfoMethods<D> for GPUAdapterInfo<D> {
    /// <https://gpuweb.github.io/gpuweb/#dom-gpuadapterinfo-vendor>
    fn Vendor(&self) -> DOMString {
        self.identity(&self.vendor)
    }

    /// <https://gpuweb.github.io/gpuweb/#dom-gpuadapterinfo-architecture>
    fn Architecture(&self) -> DOMString {
        self.identity(&self.architecture)
    }

    /// <https://gpuweb.github.io/gpuweb/#dom-gpuadapterinfo-device>
    fn Device(&self) -> DOMString {
        self.identity(&self.device)
    }

    /// <https://gpuweb.github.io/gpuweb/#dom-gpuadapterinfo-description>
    fn Description(&self) -> DOMString {
        self.identity(&self.description)
    }

    /// <https://gpuweb.github.io/gpuweb/#dom-gpuadapterinfo-subgroupminsize>
    fn SubgroupMinSize(&self) -> u32 {
        // Subgroup sizes differ by vendor, so they are withheld like the
        // strings, by reporting the widest range the spec allows: the real
        // sizes are within it.
        if self.is_protected() {
            return 4;
        }
        self.subgroup_min_size
    }

    /// <https://gpuweb.github.io/gpuweb/#dom-gpuadapterinfo-subgroupmaxsize>
    fn SubgroupMaxSize(&self) -> u32 {
        if self.is_protected() {
            return 128;
        }
        self.subgroup_max_size
    }

    /// <https://gpuweb.github.io/gpuweb/#dom-gpuadapterinfo-isfallbackadapter>
    fn IsFallbackAdapter(&self) -> bool {
        self.is_fallback_adapter
    }
}
