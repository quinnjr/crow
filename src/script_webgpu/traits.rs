/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::cell::Ref;
use std::rc::Rc;
use std::sync::Arc;

use euclid::default::Size2D;
use js::context::NoGC;
use serde_core::Serialize;

use crate::base::generic_channel::GenericCallback;
use crate::pixels::Snapshot;
use crate::script_bindings::DomTypes;
use crate::script_bindings::callback::{CallbackContainer, HasCallbackHolder, RootedCallback};
use crate::script_bindings::error::{Error, Fallible};
use crate::script_bindings::reflector::{DomGlobalGeneric, DomObject};
use crate::script_bindings::tasks::TaskOnce;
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
use crate::script_webgpu::identityhub::IdentityHub;
use crate::script_webgpu::wgsllanguagefeatures::WGSLLanguageFeatures;
use crate::url::MutableOrigin;
use crate::webgpu_traits::{
    BufferAccessError, Mapping, ShaderCompilationInfo, WebGPUAdapterResponse,
    WebGPUComputePipelineResponse, WebGPUDeviceResponse, WebGPUPoppedErrorScopeResponse,
    WebGPURenderPipelineResponse,
};

// This trait enforces the equivalence of all local types with the types in DomTypes.
trait_set::trait_set! {
pub trait Equivalence = DomTypes<
    GPU = GPU<Self>,
        GPUAdapter = GPUAdapter<Self>,
        GPUAdapterInfo = GPUAdapterInfo<Self>,
        GPUBindGroup = GPUBindGroup<Self>,
        GPUBindGroupLayout = GPUBindGroupLayout<Self>,
        GPUBuffer = GPUBuffer<Self>,
        GPUBufferUsage = GPUBufferUsage<Self>,
        GPUColorWrite = GPUColorWrite<Self>,
        GPUCommandBuffer = GPUCommandBuffer<Self>,
        GPUCommandEncoder = GPUCommandEncoder<Self>,
        GPUCompilationInfo = GPUCompilationInfo<Self>,
        GPUCompilationMessage = GPUCompilationMessage<Self>,
        GPUComputePassEncoder = GPUComputePassEncoder<Self>,
        GPUComputePipeline = GPUComputePipeline<Self>,
        GPUDevice = GPUDevice<Self>,
        GPUDeviceLostInfo = GPUDeviceLostInfo<Self>,
        GPUError = GPUError<Self>,
        GPUExternalTexture = GPUExternalTexture<Self>,
        GPUInternalError = GPUInternalError<Self>,
        GPUMapMode = GPUMapMode<Self>,
        GPUOutOfMemoryError = GPUOutOfMemoryError<Self>,
        GPUPipelineError = GPUPipelineError<Self>,
        GPUPipelineLayout = GPUPipelineLayout<Self>,
        GPUQueue = GPUQueue<Self>,
        GPUQuerySet = GPUQuerySet<Self>,
        GPURenderBundle = GPURenderBundle<Self>,
        GPURenderBundleEncoder = GPURenderBundleEncoder<Self>,
        GPURenderPassEncoder = GPURenderPassEncoder<Self>,
        GPURenderPipeline = GPURenderPipeline<Self>,
        GPUSampler = GPUSampler<Self>,
        GPUShaderModule = GPUShaderModule<Self>,
        GPUShaderStage = GPUShaderStage<Self>,
        GPUSupportedFeatures = GPUSupportedFeatures<Self>,
        GPUSupportedLimits = GPUSupportedLimits<Self>,
        GPUTexture = GPUTexture<Self>,
        GPUTextureUsage = GPUTextureUsage<Self>,
        GPUTextureView = GPUTextureView<Self>,
        GPUUncapturedErrorEvent = GPUUncapturedErrorEvent<Self>,
        GPUValidationError = GPUValidationError<Self>,
        WGSLLanguageFeatures = WGSLLanguageFeatures<Self>,
        // End of Equivalence
        GPU: DomGlobalGeneric<Self>,
        GPUAdapter: DomGlobalGeneric<Self>,
        GPUComputePipeline: DomGlobalGeneric<Self>,
        GPUCommandEncoder: DomGlobalGeneric<Self>,
        GPUDevice: DomGlobalGeneric<Self>,
        GPURenderBundleEncoder: DomGlobalGeneric<Self>,
        GPURenderPipeline: DomGlobalGeneric<Self>,
        GPUQueue: DomGlobalGeneric<Self>,
        GPUTexture: DomGlobalGeneric<Self>,
        // Other bounds
        HTMLVideoElement: WebGPUHTMLVideoTrait<Self>,
        // General Bounds
        GlobalScope: WebGPUGlobalTrait<Self>,
        EventTarget: EventTargetTrait<Self>>;

    pub trait WebGPUPromise<D: DomTypes> =
        WebGPUPromiseCallbackTrait<D, GPU<D>, WebGPUAdapterResponse>
        + WebGPUPromiseCallbackTrait<D, GPUAdapter<D>, WebGPUDeviceResponse>
        + WebGPUPromiseCallbackTrait<D, GPUBuffer<D>, Result<Mapping, BufferAccessError>>
        + WebGPUPromiseCallbackTrait<D, GPUDevice<D>, WebGPUPoppedErrorScopeResponse>
        + WebGPUPromiseCallbackTrait<D, GPUDevice<D>, WebGPUComputePipelineResponse>
        + WebGPUPromiseCallbackTrait<D, GPUDevice<D>, WebGPURenderPipelineResponse>
        + WebGPUPromiseCallbackTrait<D, GPUQueue<D>, ()>
        + WebGPUPromiseCallbackTrait<D, GPUShaderModule<D>, Option<ShaderCompilationInfo>>
;
}

/// Trait for sending Promise callbacks
pub trait WebGPUPromiseCallbackTrait<D: DomTypes, S, T: Serialize + 'static + Send> {
    fn callback_promise_dom_manipulation_task_source(&self, d: &S) -> GenericCallback<T>;
}

pub trait WebGPUGlobalTrait<D: DomTypes>: Sized + DomObject {
    fn global_wgpu_id_hub(&self) -> Arc<IdentityHub>;
    fn queue_webgpu_task_source(&self, task: impl TaskOnce + 'static);
    fn add_webgpu_device(&self, device: &GPUDevice<D>);
    /// The canvas fingerprinting protection that applies to GPU buffer contents
    /// this global reads back.
    fn fingerprint_protection(&self) -> crate::pixels::FingerprintProtection;
}

#[expect(clippy::type_complexity)]
pub trait WebGPUHTMLVideoTrait<D: DomTypes>: OriginIsCleanTrait {
    fn planar_video_for_webgpu(
        &self,
        device: &GPUDevice<D>,
    ) -> Fallible<(
        Size2D<u32>,
        Option<Rc<crate::script_webgpu::gpuexternaltexture::PlanarTexture<D>>>,
    )>;
    fn is_usable(&self) -> bool;
    fn get_current_frame_data(&self) -> Option<Snapshot>;
}

pub trait EventTargetTrait<D: DomTypes> {
    fn new_inherited() -> D::EventTarget;
    fn get_event_handler_common<T: CallbackContainer>(
        &self,
        cx: &mut js::context::JSContext,
        ty: &str,
    ) -> Option<RootedCallback<T>>;
    fn set_event_handler_common<T: HasCallbackHolder>(
        &self,
        cx: &mut js::context::JSContext,
        ty: &str,
        listener: Option<RootedCallback<T>>,
    );
}

pub trait OriginIsCleanTrait {
    fn origin_is_clean(&self) -> bool;
}

pub trait ImageBitmapTrait: OriginIsCleanTrait {
    fn bitmap_data(&self) -> Ref<'_, Option<Snapshot>>;
}

pub trait ImageDataTrait {
    fn is_detached(&self, cx: &mut js::context::JSContext) -> bool;
    fn get_snapshot(&self, no_gc: &NoGC) -> Snapshot;
}

pub trait HtmlImageElementTrait {
    fn is_usable(&self) -> Result<bool, Error>;
    fn get_raster_image_data(&self) -> Option<Snapshot>;
    fn same_origin(&self, origin: &MutableOrigin) -> bool;
}

pub trait OffscreenCanvasTrait: OriginIsCleanTrait {
    fn get_image_data(&self) -> Option<Snapshot>;
}

pub trait HtmlCanvasElementTrait: OriginIsCleanTrait {
    fn is_valid(&self) -> bool;
    fn get_image_data(&self) -> Option<Snapshot>;
}
