/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::cell::Ref;
use std::rc::Rc;
use std::sync::Arc;

use euclid::default::Size2D;
use js::context::NoGC;
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::base::generic_channel::GenericCallback;
use crate::pixels::Snapshot;
use crate::script::dom::GlobalScope;
use crate::script::dom::bindings::reflector::DomGlobal;
use crate::script::dom::promise::RootedPromise;
use crate::script::dom::types::{
    EventTarget, HTMLCanvasElement, HTMLImageElement, HTMLVideoElement, ImageBitmap, ImageData,
    OffscreenCanvas,
};
use crate::script::routed_promise::{RoutedPromiseListener, callback_promise};
use crate::script::tasks::task::TaskOnce;
use crate::script_bindings::DomTypes;
use crate::script_bindings::callback::{CallbackContainer, HasCallbackHolder, RootedCallback};
use crate::script_bindings::error::{Error, Fallible};
use crate::script_bindings::reflector::{DomGlobalGeneric, DomObject};
use crate::script_webgpu::traits::{
    EventTargetTrait, HtmlCanvasElementTrait, HtmlImageElementTrait, ImageBitmapTrait,
    ImageDataTrait, OffscreenCanvasTrait, OriginIsCleanTrait, WebGPUGlobalTrait,
    WebGPUHTMLVideoTrait, WebGPUPromiseCallbackTrait,
};
use crate::url::MutableOrigin;

pub(crate) mod gpu {
    #[expect(clippy::upper_case_acronyms)]
    pub(crate) type GPU = crate::script_webgpu::gpu::GPU<crate::script::DomTypeHolder>;
}
pub(crate) mod gpuadapter {
    pub(crate) type GPUAdapter =
        crate::script_webgpu::gpuadapter::GPUAdapter<crate::script::DomTypeHolder>;
}
pub(crate) mod gpuadapterinfo {
    pub(crate) type GPUAdapterInfo =
        crate::script_webgpu::gpuadapterinfo::GPUAdapterInfo<crate::script::DomTypeHolder>;
}
pub(crate) mod gpubindgroup {
    pub(crate) type GPUBindGroup =
        crate::script_webgpu::gpubindgroup::GPUBindGroup<crate::script::DomTypeHolder>;
}
pub(crate) mod gpubindgrouplayout {
    pub(crate) type GPUBindGroupLayout =
        crate::script_webgpu::gpubindgrouplayout::GPUBindGroupLayout<crate::script::DomTypeHolder>;
}
pub(crate) mod gpubuffer {
    pub(crate) type GPUBuffer =
        crate::script_webgpu::gpubuffer::GPUBuffer<crate::script::DomTypeHolder>;
}
pub(crate) mod gpubufferusage {
    pub(crate) type GPUBufferUsage =
        crate::script_webgpu::gpubufferusage::GPUBufferUsage<crate::script::DomTypeHolder>;
}
pub(crate) mod gpucanvascontext;
pub(crate) mod gpucolorwrite {
    pub(crate) type GPUColorWrite =
        crate::script_webgpu::gpucolorwrite::GPUColorWrite<crate::script::DomTypeHolder>;
}
pub(crate) mod gpucommandbuffer {
    pub(crate) type GPUCommandBuffer =
        crate::script_webgpu::gpucommandbuffer::GPUCommandBuffer<crate::script::DomTypeHolder>;
}
pub(crate) mod gpucommandencoder {
    pub(crate) type GPUCommandEncoder =
        crate::script_webgpu::gpucommandencoder::GPUCommandEncoder<crate::script::DomTypeHolder>;
}
pub(crate) mod gpucompilationinfo {
    pub(crate) type GPUCompilationInfo =
        crate::script_webgpu::gpucompilationinfo::GPUCompilationInfo<crate::script::DomTypeHolder>;
}
pub(crate) mod gpucompilationmessage {
    pub(crate) type GPUCompilationMessage =
        crate::script_webgpu::gpucompilationmessage::GPUCompilationMessage<
            crate::script::DomTypeHolder,
        >;
}
pub(crate) mod gpucomputepassencoder {
    pub(crate) type GPUComputePassEncoder =
        crate::script_webgpu::gpucomputepassencoder::GPUComputePassEncoder<
            crate::script::DomTypeHolder,
        >;
}
pub(crate) mod gpucomputepipeline {
    pub(crate) type GPUComputePipeline =
        crate::script_webgpu::gpucomputepipeline::GPUComputePipeline<crate::script::DomTypeHolder>;
}
pub(crate) mod gpudevice {
    pub(crate) type GPUDevice =
        crate::script_webgpu::gpudevice::GPUDevice<crate::script::DomTypeHolder>;
}
pub(crate) mod gpudevicelostinfo {
    pub(crate) type GPUDeviceLostInfo =
        crate::script_webgpu::gpudevicelostinfo::GPUDeviceLostInfo<crate::script::DomTypeHolder>;
}
pub(crate) mod gpuerror {
    pub(crate) type GPUError =
        crate::script_webgpu::gpuerror::GPUError<crate::script::DomTypeHolder>;
}
pub(crate) mod gpuexternaltexture {
    pub(crate) type GPUExternalTexture =
        crate::script_webgpu::gpuexternaltexture::GPUExternalTexture<crate::script::DomTypeHolder>;
    pub(crate) type PlanarTexture =
        crate::script_webgpu::gpuexternaltexture::PlanarTexture<crate::script::DomTypeHolder>;
}
pub(crate) mod gpuinternalerror {
    pub(crate) type GPUInternalError =
        crate::script_webgpu::gpuinternalerror::GPUInternalError<crate::script::DomTypeHolder>;
}
pub(crate) mod gpumapmode {
    pub(crate) type GPUMapMode =
        crate::script_webgpu::gpumapmode::GPUMapMode<crate::script::DomTypeHolder>;
}
pub(crate) mod gpuoutofmemoryerror {
    pub(crate) type GPUOutOfMemoryError =
        crate::script_webgpu::gpuoutofmemoryerror::GPUOutOfMemoryError<
            crate::script::DomTypeHolder,
        >;
}
pub(crate) mod gpupipelineerror {
    pub(crate) type GPUPipelineError =
        crate::script_webgpu::gpupipelineerror::GPUPipelineError<crate::script::DomTypeHolder>;
}
pub(crate) mod gpupipelinelayout {
    pub(crate) type GPUPipelineLayout =
        crate::script_webgpu::gpupipelinelayout::GPUPipelineLayout<crate::script::DomTypeHolder>;
}
pub(crate) mod gpuqueryset {
    pub(crate) type GPUQuerySet =
        crate::script_webgpu::gpuqueryset::GPUQuerySet<crate::script::DomTypeHolder>;
}
pub(crate) mod gpuqueue {
    pub(crate) type GPUQueue =
        crate::script_webgpu::gpuqueue::GPUQueue<crate::script::DomTypeHolder>;
}
pub(crate) mod gpurenderbundle {
    pub(crate) type GPURenderBundle =
        crate::script_webgpu::gpurenderbundle::GPURenderBundle<crate::script::DomTypeHolder>;
}
pub(crate) mod gpurenderbundleencoder {
    pub(crate) type GPURenderBundleEncoder =
        crate::script_webgpu::gpurenderbundleencoder::GPURenderBundleEncoder<
            crate::script::DomTypeHolder,
        >;
}
pub(crate) mod gpurenderpassencoder {
    pub(crate) type GPURenderPassEncoder =
        crate::script_webgpu::gpurenderpassencoder::GPURenderPassEncoder<
            crate::script::DomTypeHolder,
        >;
}
pub(crate) mod gpurenderpipeline {
    pub(crate) type GPURenderPipeline =
        crate::script_webgpu::gpurenderpipeline::GPURenderPipeline<crate::script::DomTypeHolder>;
}
pub(crate) mod gpusampler {
    pub(crate) type GPUSampler =
        crate::script_webgpu::gpusampler::GPUSampler<crate::script::DomTypeHolder>;
}
pub(crate) mod gpushadermodule {
    pub(crate) type GPUShaderModule =
        crate::script_webgpu::gpushadermodule::GPUShaderModule<crate::script::DomTypeHolder>;
}
pub(crate) mod gpushaderstage {
    pub(crate) type GPUShaderStage =
        crate::script_webgpu::gpushaderstage::GPUShaderStage<crate::script::DomTypeHolder>;
}
pub(crate) mod gpusupportedfeatures {
    pub(crate) type GPUSupportedFeatures =
        crate::script_webgpu::gpusupportedfeatures::GPUSupportedFeatures<
            crate::script::DomTypeHolder,
        >;
}
pub(crate) mod gpusupportedlimits {
    pub(crate) type GPUSupportedLimits =
        crate::script_webgpu::gpusupportedlimits::GPUSupportedLimits<crate::script::DomTypeHolder>;
}
pub(crate) mod gputexture {
    pub(crate) type GPUTexture =
        crate::script_webgpu::gputexture::GPUTexture<crate::script::DomTypeHolder>;
}
pub(crate) mod gputextureusage {
    pub(crate) type GPUTextureUsage =
        crate::script_webgpu::gputextureusage::GPUTextureUsage<crate::script::DomTypeHolder>;
}
pub(crate) mod gputextureview {
    pub(crate) type GPUTextureView =
        crate::script_webgpu::gputextureview::GPUTextureView<crate::script::DomTypeHolder>;
}
pub(crate) mod gpuuncapturederrorevent {
    pub(crate) type GPUUncapturedErrorEvent =
        crate::script_webgpu::gpuuncapturederrorevent::GPUUncapturedErrorEvent<
            crate::script::DomTypeHolder,
        >;
}
pub(crate) mod gpuvalidationerror {
    pub(crate) type GPUValidationError =
        crate::script_webgpu::gpuvalidationerror::GPUValidationError<crate::script::DomTypeHolder>;
}
pub(crate) mod identityhub {
    pub(crate) type IdentityHub = crate::script_webgpu::identityhub::IdentityHub;
}
pub(crate) mod wgsllanguagefeatures {
    pub(crate) type WGSLLanguageFeatures =
        crate::script_webgpu::wgsllanguagefeatures::WGSLLanguageFeatures<
            crate::script::DomTypeHolder,
        >;
}

impl<S, T> WebGPUPromiseCallbackTrait<crate::script::DomTypeHolder, S, T> for RootedPromise
where
    S: DomObject
        + DomGlobalGeneric<crate::script::DomTypeHolder>
        + RoutedPromiseListener<crate::script::DomTypeHolder, T>,
    T: Serialize + 'static + Send + DeserializeOwned,
{
    fn callback_promise_dom_manipulation_task_source(&self, d: &S) -> GenericCallback<T> {
        let task_manager = <S as DomGlobal>::global(d).task_manager();
        callback_promise(self, d, task_manager.dom_manipulation_task_source())
    }
}

impl WebGPUGlobalTrait<crate::script::DomTypeHolder> for GlobalScope {
    fn global_wgpu_id_hub(&self) -> Arc<crate::script_webgpu::identityhub::IdentityHub> {
        self.wgpu_id_hub()
    }

    fn queue_webgpu_task_source(&self, task: impl TaskOnce + 'static) {
        self.task_manager().webgpu_task_source().queue(task);
    }

    fn add_webgpu_device(
        &self,
        device: &crate::script_webgpu::gpudevice::GPUDevice<crate::script::DomTypeHolder>,
    ) {
        self.add_gpu_device(device)
    }

    fn fingerprint_protection(&self) -> crate::pixels::FingerprintProtection {
        crate::script::dom::canvas::fingerprint_protection::fingerprint_protection(self)
    }
}

impl WebGPUHTMLVideoTrait<crate::script::DomTypeHolder> for HTMLVideoElement {
    fn planar_video_for_webgpu(
        &self,
        device: &crate::script_webgpu::gpudevice::GPUDevice<crate::script::DomTypeHolder>,
    ) -> Fallible<(
        Size2D<u32>,
        Option<
            Rc<
                crate::script_webgpu::gpuexternaltexture::PlanarTexture<
                    crate::script::DomTypeHolder,
                >,
            >,
        >,
    )> {
        HTMLVideoElement::planar_video_for_webgpu(self, device)
    }

    fn is_usable(&self) -> bool {
        HTMLVideoElement::is_usable(self)
    }

    fn get_current_frame_data(&self) -> Option<crate::pixels::Snapshot> {
        HTMLVideoElement::get_current_frame_data(self)
    }
}

impl EventTargetTrait<crate::script::DomTypeHolder> for EventTarget {
    fn new_inherited() -> <crate::script::DomTypeHolder as DomTypes>::EventTarget {
        EventTarget::new_inherited()
    }

    fn get_event_handler_common<T: CallbackContainer>(
        &self,
        cx: &mut js::context::JSContext,
        ty: &str,
    ) -> Option<RootedCallback<T>> {
        EventTarget::get_event_handler_common(self, cx, ty)
    }

    fn set_event_handler_common<T: HasCallbackHolder>(
        &self,
        cx: &mut js::context::JSContext,
        ty: &str,
        listener: Option<RootedCallback<T>>,
    ) {
        EventTarget::set_event_handler_common(self, cx, ty, listener);
    }
}

impl OriginIsCleanTrait for HTMLVideoElement {
    fn origin_is_clean(&self) -> bool {
        HTMLVideoElement::origin_is_clean(self)
    }
}

impl OriginIsCleanTrait for ImageBitmap {
    fn origin_is_clean(&self) -> bool {
        ImageBitmap::origin_is_clean(self)
    }
}

impl ImageBitmapTrait for ImageBitmap {
    fn bitmap_data(&self) -> Ref<'_, Option<Snapshot>> {
        ImageBitmap::bitmap_data(self)
    }
}

impl ImageDataTrait for ImageData {
    fn is_detached(&self, cx: &mut js::context::JSContext) -> bool {
        ImageData::is_detached(self, cx)
    }
    fn get_snapshot(&self, no_gc: &NoGC) -> Snapshot {
        ImageData::get_snapshot(self, no_gc)
    }
}

impl HtmlImageElementTrait for HTMLImageElement {
    fn is_usable(&self) -> Result<bool, Error> {
        HTMLImageElement::is_usable(self)
    }
    fn get_raster_image_data(&self) -> Option<Snapshot> {
        HTMLImageElement::get_raster_image_data(self)
    }
    fn same_origin(&self, origin: &MutableOrigin) -> bool {
        HTMLImageElement::same_origin(self, origin)
    }
}

impl OriginIsCleanTrait for OffscreenCanvas {
    fn origin_is_clean(&self) -> bool {
        OffscreenCanvas::origin_is_clean(self)
    }
}

impl OffscreenCanvasTrait for OffscreenCanvas {
    fn get_image_data(&self) -> Option<Snapshot> {
        OffscreenCanvas::get_image_data(self)
    }
}

impl OriginIsCleanTrait for HTMLCanvasElement {
    fn origin_is_clean(&self) -> bool {
        HTMLCanvasElement::origin_is_clean(self)
    }
}

impl HtmlCanvasElementTrait for HTMLCanvasElement {
    fn is_valid(&self) -> bool {
        HTMLCanvasElement::is_valid(self)
    }
    fn get_image_data(&self) -> Option<Snapshot> {
        HTMLCanvasElement::get_image_data(self)
    }
}
