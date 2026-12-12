/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::collections::HashMap;
use std::marker::PhantomData;

use js::context::{JSContext, NoGC};
use log::warn;
use satellite_macros::{JSTraceable, MallocSizeOf, dom_struct};

use crate::script_bindings::DomTypes;
use crate::script_bindings::cell::DomRefCell;
use crate::script_bindings::codegen::GenericBindings::WebGPUBinding::{
    GPUCommandBufferMethods, GPUCommandBufferWrap,
};
use crate::script_bindings::reflector::{Reflector, reflect_dom_object_with_wrap};
use crate::script_webgpu::dom::bindings::root::{Dom, DomRoot};
use crate::script_webgpu::dom::bindings::str::USVString;
use crate::script_webgpu::traits::Equivalence;
use crate::webgpu_traits::{WebGPU, WebGPUCommandBuffer, WebGPURequest};

#[derive(JSTraceable, MallocSizeOf)]
struct DroppableGPUCommandBuffer {
    #[no_trace]
    channel: WebGPU,
    #[no_trace]
    command_buffer: WebGPUCommandBuffer,
}

impl Drop for DroppableGPUCommandBuffer {
    fn drop(&mut self) {
        if let Err(e) = self
            .channel
            .0
            .send(WebGPURequest::DropCommandBuffer(self.command_buffer.0))
        {
            warn!(
                "Failed to send DropCommandBuffer({:?}) ({})",
                self.command_buffer.0, e
            );
        }
    }
}

/// A `copyBufferToBuffer` in a command buffer, recorded for canvas
/// fingerprinting protection.
#[derive(JSTraceable, MallocSizeOf)]
#[cfg_attr(crown, crown::unrooted_must_root_lint::must_root)]
pub(crate) struct BufferCopy<D: DomTypes> {
    source: Dom<D::GPUBuffer>,
    destination: Dom<D::GPUBuffer>,
}

impl<D: DomTypes> BufferCopy<D> {
    pub(crate) fn new(source: &D::GPUBuffer, destination: &D::GPUBuffer) -> Self {
        Self {
            source: Dom::from_ref(source),
            destination: Dom::from_ref(destination),
        }
    }

    /// The buffers this copies between, by address, to tell pairs apart.
    pub(crate) fn key(source: &D::GPUBuffer, destination: &D::GPUBuffer) -> (usize, usize) {
        (
            source as *const D::GPUBuffer as usize,
            destination as *const D::GPUBuffer as usize,
        )
    }
}

#[dom_struct]
pub struct GPUCommandBuffer<D: DomTypes> {
    reflector_: Reflector,
    label: DomRefCell<USVString>,
    droppable: DroppableGPUCommandBuffer,
    buffer_copies: DomRefCell<Vec<BufferCopy<D>>>,
    #[no_trace = "PhantomData does not exist"]
    phantom: PhantomData<D>,
}

impl<D: Equivalence> GPUCommandBuffer<D> {
    fn new_inherited(
        channel: WebGPU,
        command_buffer: WebGPUCommandBuffer,
        label: USVString,
    ) -> Self {
        Self {
            reflector_: Reflector::new(),
            label: DomRefCell::new(label),
            droppable: DroppableGPUCommandBuffer {
                channel,
                command_buffer,
            },
            buffer_copies: Default::default(),
            phantom: PhantomData,
        }
    }

    pub(crate) fn new(
        cx: &mut JSContext,
        global: &D::GlobalScope,
        channel: WebGPU,
        command_buffer: WebGPUCommandBuffer,
        label: USVString,
    ) -> DomRoot<Self> {
        reflect_dom_object_with_wrap::<D, _, _>(
            cx,
            Box::new(GPUCommandBuffer::new_inherited(
                channel,
                command_buffer,
                label,
            )),
            global,
            GPUCommandBufferWrap::<D>,
        )
    }
}

impl<D: DomTypes> GPUCommandBuffer<D> {
    pub fn id(&self) -> WebGPUCommandBuffer {
        self.droppable.command_buffer
    }
}

impl<D: Equivalence> GPUCommandBuffer<D> {
    /// Take the buffer copies recorded by the encoder this was finished from,
    /// leaving `copies` empty.
    pub(crate) fn take_buffer_copies_from(&self, copies: &DomRefCell<Vec<BufferCopy<D>>>) {
        std::mem::swap(
            &mut *self.buffer_copies.borrow_mut(),
            &mut *copies.borrow_mut(),
        );
    }

    /// Mark the destinations of this command buffer's buffer copies whose
    /// source may hold GPU output, for canvas fingerprinting protection. Call
    /// on submission, in submission order: that is the order in which the
    /// copies run.
    pub(crate) fn propagate_gpu_output_marks(&self) {
        // The copies are recorded once per pair of buffers, not in the order
        // they run, so a buffer is marked if GPU output could reach it
        // through any chain of them: follow the copies from each marked
        // buffer, once per buffer marked.
        let buffer_copies = self.buffer_copies.borrow();
        let address = |buffer: &D::GPUBuffer| buffer as *const D::GPUBuffer as usize;
        let mut copies_from: HashMap<usize, Vec<&D::GPUBuffer>> = HashMap::new();
        for copy in buffer_copies.iter() {
            copies_from
                .entry(address(&copy.source))
                .or_default()
                .push(&copy.destination);
        }
        let mut to_follow: Vec<&D::GPUBuffer> = buffer_copies
            .iter()
            .map(|copy| &*copy.source)
            .filter(|source| source.may_hold_gpu_output())
            .collect();
        while let Some(buffer) = to_follow.pop() {
            for &destination in copies_from.get(&address(buffer)).into_iter().flatten() {
                if !destination.may_hold_gpu_output() {
                    destination.mark_may_hold_gpu_output();
                    to_follow.push(destination);
                }
            }
        }
    }
}

impl<D: DomTypes> GPUCommandBufferMethods<D> for GPUCommandBuffer<D> {
    /// <https://gpuweb.github.io/gpuweb/#dom-gpuobjectbase-label>
    fn Label(&self) -> USVString {
        self.label.borrow().clone()
    }

    /// <https://gpuweb.github.io/gpuweb/#dom-gpuobjectbase-label>
    fn SetLabel(&self, no_gc: &NoGC, value: USVString) {
        *self.label.safe_borrow_mut(no_gc) = value;
    }
}
