/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

// Register the linter `crown`, which is the Servo-specific linter for the script crate.

pub mod datablock;
pub mod gpu;
pub mod gpuadapter;
pub mod gpuadapterinfo;
pub mod gpubindgroup;
pub mod gpubindgrouplayout;
pub mod gpubuffer;
pub mod gpubufferusage;
pub mod gpucolorwrite;
pub mod gpucommandbuffer;
pub mod gpucommandencoder;
pub mod gpucompilationinfo;
pub mod gpucompilationmessage;
pub mod gpucomputepassencoder;
pub mod gpucomputepipeline;
pub mod gpuconvert;
pub mod gpudevice;
pub mod gpudevicelostinfo;
pub mod gpuerror;
pub mod gpuexternaltexture;
pub mod gpuinternalerror;
pub mod gpumapmode;
pub mod gpuoutofmemoryerror;
pub mod gpupipelineerror;
pub mod gpupipelinelayout;
pub mod gpuqueryset;
pub mod gpuqueue;
pub mod gpurenderbundle;
pub mod gpurenderbundleencoder;
pub mod gpurenderpassencoder;
pub mod gpurenderpipeline;
pub mod gpusampler;
pub mod gpushadermodule;
pub mod gpushaderstage;
pub mod gpusupportedfeatures;
pub mod gpusupportedlimits;
pub mod gputexture;
pub mod gputextureusage;
pub mod gputextureview;
pub mod gpuuncapturederrorevent;
pub mod gpuvalidationerror;
pub mod identityhub;
pub mod traits;
pub mod wgsllanguagefeatures;

pub(crate) use js::gc::Traceable as JSTraceable;
pub(crate) use jstraceable_derive::JSTraceable;

use crate::webgpu_traits::id::PipelineLayoutId;

pub enum PipelineLayout {
    Implicit,
    Explicit(PipelineLayoutId),
}

impl PipelineLayout {
    pub fn explicit(&self) -> Option<PipelineLayoutId> {
        match self {
            PipelineLayout::Explicit(layout_id) => Some(*layout_id),
            PipelineLayout::Implicit => None,
        }
    }
}

// Reexports
pub(crate) mod dom {
    pub(crate) mod types {}
    pub(crate) mod bindings {
        pub(crate) use crate::script_bindings::*;
    }
}

/// Generated JS-Rust bindings.
#[expect(non_snake_case)]
pub(crate) mod codegen {
    #[expect(unused)]
    pub(crate) mod Bindings {
        use std::ptr;

        use js::context::JSContext;
        use js::gc::HandleObject;

        pub(crate) use crate::script_bindings::DomTypes;
        use crate::script_bindings::codegen::PrototypeList;
        use crate::script_bindings::conversions::IDLInterface;
        use crate::script_bindings::reflector::DomObjectWrap;
        pub(crate) use crate::script_bindings::reflector::Reflector;
        use crate::script_bindings::root::{Dom, DomRoot, Root};
        use crate::script_bindings::utils::DOMClass;
        use crate::script_bindings::weakref::WeakReferenceable;
        use crate::script_webgpu::gpu::GPU;
        use crate::script_webgpu::gpuadapter::GPUAdapter;
        use crate::script_webgpu::gpuadapterinfo::GPUAdapterInfo;
        use crate::script_webgpu::gpubindgroup::GPUBindGroup;
        use crate::script_webgpu::gpubindgrouplayout::GPUBindGroupLayout;
        use crate::script_webgpu::gpubuffer::GPUBuffer;
        use crate::script_webgpu::gpubufferusage::GPUBufferUsage;
        use crate::script_webgpu::gpucolorwrite::GPUColorWrite;
        use crate::script_webgpu::gpucommandbuffer::GPUCommandBuffer;
        use crate::script_webgpu::gpucommandencoder::GPUCommandEncoder;
        use crate::script_webgpu::gpucompilationinfo::GPUCompilationInfo;
        use crate::script_webgpu::gpucompilationmessage::GPUCompilationMessage;
        use crate::script_webgpu::gpucomputepassencoder::GPUComputePassEncoder;
        use crate::script_webgpu::gpucomputepipeline::GPUComputePipeline;
        use crate::script_webgpu::gpudevice::GPUDevice;
        use crate::script_webgpu::gpudevicelostinfo::GPUDeviceLostInfo;
        use crate::script_webgpu::gpuerror::GPUError;
        use crate::script_webgpu::gpuexternaltexture::GPUExternalTexture;
        use crate::script_webgpu::gpuinternalerror::GPUInternalError;
        use crate::script_webgpu::gpumapmode::GPUMapMode;
        use crate::script_webgpu::gpuoutofmemoryerror::GPUOutOfMemoryError;
        use crate::script_webgpu::gpupipelineerror::GPUPipelineError;
        use crate::script_webgpu::gpupipelinelayout::GPUPipelineLayout;
        use crate::script_webgpu::gpuqueryset::GPUQuerySet;
        use crate::script_webgpu::gpuqueue::GPUQueue;
        use crate::script_webgpu::gpurenderbundle::GPURenderBundle;
        use crate::script_webgpu::gpurenderbundleencoder::GPURenderBundleEncoder;
        use crate::script_webgpu::gpurenderpassencoder::GPURenderPassEncoder;
        use crate::script_webgpu::gpurenderpipeline::GPURenderPipeline;
        use crate::script_webgpu::gpusampler::GPUSampler;
        use crate::script_webgpu::gpushadermodule::GPUShaderModule;
        use crate::script_webgpu::gpushaderstage::GPUShaderStage;
        use crate::script_webgpu::gpusupportedfeatures::GPUSupportedFeatures;
        use crate::script_webgpu::gpusupportedlimits::GPUSupportedLimits;
        use crate::script_webgpu::gputexture::GPUTexture;
        use crate::script_webgpu::gputextureusage::GPUTextureUsage;
        use crate::script_webgpu::gputextureview::GPUTextureView;
        use crate::script_webgpu::gpuuncapturederrorevent::GPUUncapturedErrorEvent;
        use crate::script_webgpu::gpuvalidationerror::GPUValidationError;
        use crate::script_webgpu::traits::Equivalence;
        use crate::script_webgpu::wgsllanguagefeatures::WGSLLanguageFeatures;
        include!(concat!(
            env!("OUT_DIR"),
            "/script_webgpu/ConcreteBindings/WebGPUBinding.rs"
        ));
        include!(concat!(
            env!("OUT_DIR"),
            "/script_webgpu/ConcreteInheritTypes.rs"
        ));
    }
}
